//! Supabase REST (`/auth/v1`, `/rest/v1`, `/storage/v1`) client for native Linux and Wasm.

use chrono::{Datelike, NaiveDate};
use reqwest::Method;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sim_core::models::{ColumnMapping, ConsumptionRecord, OperatingAssumptions, ValidationReport};
use sim_core::profile::{compute_daily_profile, DayFilter, ProfileAggregation};
use uuid::Uuid;

use crate::auth::AuthSession;
use crate::cache::LocalFileCache;
use crate::config::SupabaseConfig;
use crate::dto::{
    ConsumptionDataset, Customer, DatasetStatus, NewConsumptionDataset, NewCustomer,
    NewOfferRecord, NewSimulationRun, NewSite, OfferPatch, OfferRecord, SimulationRunRecord, Site,
    UpdateCustomer, UpdateSite, CONSUMPTION_BUCKET,
};
use crate::error::SyncError;

#[derive(Debug, Clone, PartialEq)]
pub struct DatasetMetadata {
    pub row_count: i32,
    pub data_year: Option<i16>,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub daily_profile_48: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct SupabaseClient {
    config: SupabaseConfig,
    http: reqwest::Client,
}

impl SupabaseClient {
    pub fn new(config: SupabaseConfig) -> Result<Self, SyncError> {
        #[cfg(not(target_arch = "wasm32"))]
        ensure_rustls_ring_provider();

        let http = reqwest::Client::builder()
            .build()
            .map_err(|e| SyncError::Transport(e.to_string()))?;

        Ok(Self { config, http })
    }

    pub fn config(&self) -> &SupabaseConfig {
        &self.config
    }

    // -------------------------------------------------------------------------
    // Auth (`/auth/v1`)
    // -------------------------------------------------------------------------

    pub async fn sign_in_with_password(
        &self,
        email: &str,
        password: &str,
    ) -> Result<AuthSession, SyncError> {
        #[derive(Serialize)]
        struct Body<'a> {
            email: &'a str,
            password: &'a str,
        }

        let url = format!("{}/auth/v1/token?grant_type=password", self.config.url);
        let mut session: AuthSession = self
            .send_json(Method::POST, &url, None, Some(&Body { email, password }), &[])
            .await?;
        session.normalize_expiry();
        Ok(session)
    }

    pub async fn refresh_session(&self, refresh_token: &str) -> Result<AuthSession, SyncError> {
        #[derive(Serialize)]
        struct Body<'a> {
            refresh_token: &'a str,
        }

        let url = format!("{}/auth/v1/token?grant_type=refresh_token", self.config.url);
        let mut session: AuthSession = self
            .send_json(
                Method::POST,
                &url,
                None,
                Some(&Body { refresh_token }),
                &[],
            )
            .await?;
        session.normalize_expiry();
        Ok(session)
    }

    /// Refreshes the session automatically if it expires within 60 seconds.
    pub async fn ensure_valid_session(&self, session: &mut AuthSession) -> Result<(), SyncError> {
        if session.is_expired(60) {
            let refreshed = self.refresh_session(&session.refresh_token).await?;
            *session = refreshed;
        }
        Ok(())
    }

    pub async fn sign_out(&self, session: &AuthSession) -> Result<(), SyncError> {
        let url = format!("{}/auth/v1/logout", self.config.url);
        self.send_empty(Method::POST, &url, Some(&session.access_token), &[])
            .await
    }

    // -------------------------------------------------------------------------
    // Customers CRUD
    // -------------------------------------------------------------------------

    pub async fn list_customers(&self, session: &AuthSession) -> Result<Vec<Customer>, SyncError> {
        let url = format!("{}/rest/v1/customers?select=*&order=updated_at.desc", self.config.url);
        self.send_json(Method::GET, &url, Some(&session.access_token), None::<&()>, &[])
            .await
    }

    pub async fn create_customer(
        &self,
        session: &AuthSession,
        input: &NewCustomer,
    ) -> Result<Customer, SyncError> {
        let url = format!("{}/rest/v1/customers", self.config.url);
        let mut rows: Vec<Customer> = self
            .send_json(
                Method::POST,
                &url,
                Some(&session.access_token),
                Some(input),
                &[("Prefer", "return=representation")],
            )
            .await?;
        rows.pop()
            .ok_or_else(|| SyncError::NotFound("Created customer was not returned".to_string()))
    }

    pub async fn update_customer(
        &self,
        session: &AuthSession,
        customer_id: Uuid,
        patch: &UpdateCustomer,
    ) -> Result<Customer, SyncError> {
        let url = format!("{}/rest/v1/customers?id=eq.{customer_id}", self.config.url);
        let mut rows: Vec<Customer> = self
            .send_json(
                Method::PATCH,
                &url,
                Some(&session.access_token),
                Some(patch),
                &[("Prefer", "return=representation")],
            )
            .await?;
        rows.pop()
            .ok_or_else(|| SyncError::NotFound(format!("Customer {customer_id} not found")))
    }

    pub async fn delete_customer(
        &self,
        session: &AuthSession,
        customer_id: Uuid,
    ) -> Result<(), SyncError> {
        let url = format!("{}/rest/v1/customers?id=eq.{customer_id}", self.config.url);
        self.send_empty(Method::DELETE, &url, Some(&session.access_token), &[])
            .await
    }

    /// Safely deletes a customer along with all child sites, simulation runs,
    /// datasets, offers, and raw files in Supabase Storage (`consumption-files`).
    pub async fn delete_customer_cascade(
        &self,
        session: &AuthSession,
        customer_id: Uuid,
    ) -> Result<(), SyncError> {
        let sites = self.list_sites(session, customer_id).await?;
        let mut storage_paths = Vec::new();

        for site in &sites {
            let datasets = self.list_datasets(session, site.id).await?;
            for ds in datasets {
                storage_paths.push(ds.storage_path);
            }
            // Clear simulation_runs first so `fk_simulation_runs_dataset_same_site` (RESTRICT)
            // cannot block cascading deletion of consumption_datasets.
            let runs_url = format!("{}/rest/v1/simulation_runs?site_id=eq.{}", self.config.url, site.id);
            self.send_empty(Method::DELETE, &runs_url, Some(&session.access_token), &[])
                .await?;
        }

        for path in storage_paths {
            let _ = self.delete_consumption_file(session, &path).await;
        }

        self.delete_customer(session, customer_id).await
    }

    // -------------------------------------------------------------------------
    // Sites CRUD
    // -------------------------------------------------------------------------

    pub async fn list_sites(
        &self,
        session: &AuthSession,
        customer_id: Uuid,
    ) -> Result<Vec<Site>, SyncError> {
        let url = format!(
            "{}/rest/v1/sites?customer_id=eq.{customer_id}&select=*&order=created_at.asc",
            self.config.url
        );
        self.send_json(Method::GET, &url, Some(&session.access_token), None::<&()>, &[])
            .await
    }

    pub async fn create_site(
        &self,
        session: &AuthSession,
        input: &NewSite,
    ) -> Result<Site, SyncError> {
        let url = format!("{}/rest/v1/sites", self.config.url);
        let mut rows: Vec<Site> = self
            .send_json(
                Method::POST,
                &url,
                Some(&session.access_token),
                Some(input),
                &[("Prefer", "return=representation")],
            )
            .await?;
        rows.pop()
            .ok_or_else(|| SyncError::NotFound("Created site was not returned".to_string()))
    }

    pub async fn update_site(
        &self,
        session: &AuthSession,
        site_id: Uuid,
        patch: &UpdateSite,
    ) -> Result<Site, SyncError> {
        let url = format!("{}/rest/v1/sites?id=eq.{site_id}", self.config.url);
        let mut rows: Vec<Site> = self
            .send_json(
                Method::PATCH,
                &url,
                Some(&session.access_token),
                Some(patch),
                &[("Prefer", "return=representation")],
            )
            .await?;
        rows.pop()
            .ok_or_else(|| SyncError::NotFound(format!("Site {site_id} not found")))
    }

    pub async fn delete_site(&self, session: &AuthSession, site_id: Uuid) -> Result<(), SyncError> {
        let url = format!("{}/rest/v1/sites?id=eq.{site_id}", self.config.url);
        self.send_empty(Method::DELETE, &url, Some(&session.access_token), &[])
            .await
    }

    // -------------------------------------------------------------------------
    // Consumption Datasets & Storage (`consumption-files`)
    // -------------------------------------------------------------------------

    pub async fn list_datasets(
        &self,
        session: &AuthSession,
        site_id: Uuid,
    ) -> Result<Vec<ConsumptionDataset>, SyncError> {
        let url = format!(
            "{}/rest/v1/consumption_datasets?site_id=eq.{site_id}&select=*&order=version_no.desc",
            self.config.url
        );
        self.send_json(Method::GET, &url, Some(&session.access_token), None::<&()>, &[])
            .await
    }

    pub async fn find_duplicate_dataset(
        &self,
        session: &AuthSession,
        site_id: Uuid,
        sha256: &str,
    ) -> Result<Option<ConsumptionDataset>, SyncError> {
        let url = format!(
            "{}/rest/v1/consumption_datasets?site_id=eq.{site_id}&file_hash_sha256=eq.{sha256}&select=*&limit=1",
            self.config.url
        );
        let mut rows: Vec<ConsumptionDataset> = self
            .send_json(Method::GET, &url, Some(&session.access_token), None::<&()>, &[])
            .await?;
        Ok(rows.pop())
    }

    pub async fn next_dataset_version(
        &self,
        session: &AuthSession,
        site_id: Uuid,
    ) -> Result<i32, SyncError> {
        #[derive(Deserialize)]
        struct VersionRow {
            version_no: i32,
        }

        let url = format!(
            "{}/rest/v1/consumption_datasets?site_id=eq.{site_id}&select=version_no&order=version_no.desc&limit=1",
            self.config.url
        );
        let rows: Vec<VersionRow> = self
            .send_json(Method::GET, &url, Some(&session.access_token), None::<&()>, &[])
            .await?;
        Ok(rows.first().map(|r| r.version_no + 1).unwrap_or(1))
    }

    pub async fn create_dataset(
        &self,
        session: &AuthSession,
        input: &NewConsumptionDataset,
    ) -> Result<ConsumptionDataset, SyncError> {
        let url = format!("{}/rest/v1/consumption_datasets", self.config.url);
        let mut rows: Vec<ConsumptionDataset> = self
            .send_json(
                Method::POST,
                &url,
                Some(&session.access_token),
                Some(input),
                &[("Prefer", "return=representation")],
            )
            .await?;
        rows.pop()
            .ok_or_else(|| SyncError::NotFound("Created dataset was not returned".to_string()))
    }

    pub async fn mark_dataset_superseded(
        &self,
        session: &AuthSession,
        dataset_id: Uuid,
        change_reason: Option<&str>,
    ) -> Result<ConsumptionDataset, SyncError> {
        #[derive(Serialize)]
        struct Patch<'a> {
            status: DatasetStatus,
            #[serde(skip_serializing_if = "Option::is_none")]
            change_reason: Option<&'a str>,
        }

        let url = format!(
            "{}/rest/v1/consumption_datasets?id=eq.{dataset_id}",
            self.config.url
        );
        let mut rows: Vec<ConsumptionDataset> = self
            .send_json(
                Method::PATCH,
                &url,
                Some(&session.access_token),
                Some(&Patch {
                    status: DatasetStatus::Superseded,
                    change_reason,
                }),
                &[("Prefer", "return=representation")],
            )
            .await?;
        rows.pop()
            .ok_or_else(|| SyncError::NotFound(format!("Dataset {dataset_id} not found")))
    }

    /// Calls `public.activate_consumption_dataset(p_dataset_id)` to atomically archive
    /// any prior active baseline on the same site and promote `dataset_id` to `active`.
    pub async fn activate_dataset(
        &self,
        session: &AuthSession,
        dataset_id: Uuid,
    ) -> Result<ConsumptionDataset, SyncError> {
        #[derive(Serialize)]
        struct RpcBody {
            p_dataset_id: Uuid,
        }

        let url = format!(
            "{}/rest/v1/rpc/activate_consumption_dataset",
            self.config.url
        );
        self.send_json(
            Method::POST,
            &url,
            Some(&session.access_token),
            Some(&RpcBody {
                p_dataset_id: dataset_id,
            }),
            &[],
        )
        .await
    }

    pub async fn delete_dataset(
        &self,
        session: &AuthSession,
        dataset_id: Uuid,
    ) -> Result<(), SyncError> {
        let url = format!(
            "{}/rest/v1/consumption_datasets?id=eq.{dataset_id}",
            self.config.url
        );
        self.send_empty(Method::DELETE, &url, Some(&session.access_token), &[])
            .await
    }

    pub async fn upload_consumption_file(
        &self,
        session: &AuthSession,
        storage_path: &str,
        bytes: &[u8],
        content_type: &str,
    ) -> Result<(), SyncError> {
        let url = storage_object_url(&self.config.url, storage_path);
        let resp = self
            .http
            .post(&url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(&session.access_token)
            .header("content-type", content_type)
            .header("x-upsert", "true")
            .body(bytes.to_vec())
            .send()
            .await
            .map_err(|e| SyncError::Transport(e.to_string()))?;

        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body = resp.text().await.unwrap_or_default();
            return Err(SyncError::from_http(status, &body));
        }
        Ok(())
    }

    pub async fn download_consumption_file(
        &self,
        session: &AuthSession,
        storage_path: &str,
    ) -> Result<Vec<u8>, SyncError> {
        let url = storage_object_url(&self.config.url, storage_path);
        let resp = self
            .http
            .get(&url)
            .header("apikey", &self.config.anon_key)
            .bearer_auth(&session.access_token)
            .send()
            .await
            .map_err(|e| SyncError::Transport(e.to_string()))?;

        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let body = resp.text().await.unwrap_or_default();
            return Err(SyncError::from_http(status, &body));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| SyncError::Transport(e.to_string()))?;
        Ok(bytes.to_vec())
    }

    /// Reads from local cache first (`sha256`), falling back to Supabase Storage on cache miss.
    pub async fn download_consumption_file_cached(
        &self,
        session: &AuthSession,
        cache: &LocalFileCache,
        sha256: &str,
        storage_path: &str,
    ) -> Result<Vec<u8>, SyncError> {
        if let Some(hit) = cache.get(sha256)? {
            return Ok(hit);
        }
        let bytes = self.download_consumption_file(session, storage_path).await?;
        let _ = cache.put(sha256, &bytes);
        Ok(bytes)
    }

    pub async fn delete_consumption_file(
        &self,
        session: &AuthSession,
        storage_path: &str,
    ) -> Result<(), SyncError> {
        let url = storage_object_url(&self.config.url, storage_path);
        self.send_empty(Method::DELETE, &url, Some(&session.access_token), &[])
            .await
    }

    /// High-level workflow: hashes raw file, uploads to private Storage, inserts dataset row
    /// (always initially `draft` if `activate` is requested so `activate_dataset` promotes atomically),
    /// and caches the file locally.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_and_create_dataset(
        &self,
        session: &AuthSession,
        site_id: Uuid,
        label: String,
        source_filename: &str,
        raw_bytes: &[u8],
        records: &[ConsumptionRecord],
        column_mapping: ColumnMapping,
        validation_report: ValidationReport,
        operating_assumptions: OperatingAssumptions,
        tariff_context_json: Option<serde_json::Value>,
        supersedes_dataset_id: Option<Uuid>,
        change_reason: Option<String>,
        activate_after_upload: bool,
        cache: Option<&LocalFileCache>,
    ) -> Result<ConsumptionDataset, SyncError> {
        let sha256 = compute_sha256_hex(raw_bytes);
        let storage_path = build_storage_path(session.user.id, site_id, &sha256, source_filename);
        let version_no = self.next_dataset_version(session, site_id).await?;
        let meta = extract_dataset_metadata(records);
        let content_type = guess_content_type(source_filename);

        self.upload_consumption_file(session, &storage_path, raw_bytes, content_type)
            .await?;

        let new_ds = NewConsumptionDataset {
            site_id,
            version_no,
            label,
            data_year: meta.data_year,
            period_start: meta.period_start,
            period_end: meta.period_end,
            source_filename: source_filename.to_string(),
            storage_path: storage_path.clone(),
            file_hash_sha256: sha256.clone(),
            row_count: meta.row_count,
            status: DatasetStatus::Draft,
            supersedes_dataset_id,
            change_reason,
            column_mapping_json: column_mapping,
            validation_report_json: validation_report,
            daily_profile_48_json: meta.daily_profile_48,
            operating_assumptions_json: operating_assumptions,
            tariff_context_json,
        };

        let created = match self.create_dataset(session, &new_ds).await {
            Ok(ds) => ds,
            Err(err) => {
                // Best-effort cleanup so failed DB inserts do not leak orphaned files in Storage
                let _ = self.delete_consumption_file(session, &storage_path).await;
                return Err(err);
            }
        };

        if let Some(c) = cache {
            let _ = c.put(&sha256, raw_bytes);
        }

        if activate_after_upload {
            self.activate_dataset(session, created.id).await
        } else {
            Ok(created)
        }
    }

    // -------------------------------------------------------------------------
    // Offers CRUD (with Optimistic Locking)
    // -------------------------------------------------------------------------

    pub async fn list_offers(
        &self,
        session: &AuthSession,
        site_id: Uuid,
    ) -> Result<Vec<OfferRecord>, SyncError> {
        let url = format!(
            "{}/rest/v1/offers?site_id=eq.{site_id}&select=*&order=created_at.asc",
            self.config.url
        );
        self.send_json(Method::GET, &url, Some(&session.access_token), None::<&()>, &[])
            .await
    }

    pub async fn create_offer(
        &self,
        session: &AuthSession,
        input: &NewOfferRecord,
    ) -> Result<OfferRecord, SyncError> {
        let url = format!("{}/rest/v1/offers", self.config.url);
        let mut rows: Vec<OfferRecord> = self
            .send_json(
                Method::POST,
                &url,
                Some(&session.access_token),
                Some(input),
                &[("Prefer", "return=representation")],
            )
            .await?;
        rows.pop()
            .ok_or_else(|| SyncError::NotFound("Created offer was not returned".to_string()))
    }

    /// Updates an offer using optimistic locking (`version = expected_version`).
    /// Returns `SyncError::Conflict` if another device already incremented `version`.
    pub async fn update_offer_checked(
        &self,
        session: &AuthSession,
        offer_id: Uuid,
        expected_version: i32,
        patch: &OfferPatch,
    ) -> Result<OfferRecord, SyncError> {
        #[derive(Serialize)]
        struct VersionedPatch<'a> {
            name: &'a str,
            rts_config_json: &'a Option<sim_core::models::RtsConfig>,
            solar_vppa_config_json: &'a Option<sim_core::models::SolarVppaConfig>,
            wind_vppa_config_json: &'a Option<sim_core::models::WindVppaConfig>,
            version: i32,
        }

        let body = VersionedPatch {
            name: &patch.name,
            rts_config_json: &patch.rts_config_json,
            solar_vppa_config_json: &patch.solar_vppa_config_json,
            wind_vppa_config_json: &patch.wind_vppa_config_json,
            version: expected_version + 1,
        };

        let url = format!(
            "{}/rest/v1/offers?id=eq.{offer_id}&version=eq.{expected_version}",
            self.config.url
        );
        let mut rows: Vec<OfferRecord> = self
            .send_json(
                Method::PATCH,
                &url,
                Some(&session.access_token),
                Some(&body),
                &[("Prefer", "return=representation")],
            )
            .await?;

        rows.pop().ok_or_else(|| {
            SyncError::Conflict(format!(
                "Offer {offer_id} was modified on another device (expected version {expected_version})"
            ))
        })
    }

    pub async fn delete_offer(
        &self,
        session: &AuthSession,
        offer_id: Uuid,
    ) -> Result<(), SyncError> {
        let url = format!("{}/rest/v1/offers?id=eq.{offer_id}", self.config.url);
        self.send_empty(Method::DELETE, &url, Some(&session.access_token), &[])
            .await
    }

    // -------------------------------------------------------------------------
    // Simulation Runs (Immutable Snapshots)
    // -------------------------------------------------------------------------

    pub async fn list_simulation_runs(
        &self,
        session: &AuthSession,
        site_id: Uuid,
        offer_id: Option<Uuid>,
    ) -> Result<Vec<SimulationRunRecord>, SyncError> {
        let mut url = format!(
            "{}/rest/v1/simulation_runs?site_id=eq.{site_id}&select=*&order=run_at.desc",
            self.config.url
        );
        if let Some(oid) = offer_id {
            url.push_str(&format!("&offer_id=eq.{oid}"));
        }
        self.send_json(Method::GET, &url, Some(&session.access_token), None::<&()>, &[])
            .await
    }

    pub async fn create_simulation_run(
        &self,
        session: &AuthSession,
        input: &NewSimulationRun,
    ) -> Result<SimulationRunRecord, SyncError> {
        let url = format!("{}/rest/v1/simulation_runs", self.config.url);
        let mut rows: Vec<SimulationRunRecord> = self
            .send_json(
                Method::POST,
                &url,
                Some(&session.access_token),
                Some(input),
                &[("Prefer", "return=representation")],
            )
            .await?;
        rows.pop()
            .ok_or_else(|| SyncError::NotFound("Created simulation_run was not returned".to_string()))
    }

    pub async fn delete_simulation_run(
        &self,
        session: &AuthSession,
        run_id: Uuid,
    ) -> Result<(), SyncError> {
        let url = format!("{}/rest/v1/simulation_runs?id=eq.{run_id}", self.config.url);
        self.send_empty(Method::DELETE, &url, Some(&session.access_token), &[])
            .await
    }

    // -------------------------------------------------------------------------
    // Internal HTTP Transport Helpers
    // -------------------------------------------------------------------------

    async fn send_json<Req: Serialize + ?Sized, Resp: DeserializeOwned>(
        &self,
        method: Method,
        url: &str,
        bearer_token: Option<&str>,
        body: Option<&Req>,
        extra_headers: &[(&str, &str)],
    ) -> Result<Resp, SyncError> {
        let mut req = self
            .http
            .request(method, url)
            .header("apikey", &self.config.anon_key)
            .header("accept", "application/json");

        if let Some(tok) = bearer_token {
            req = req.bearer_auth(tok);
        }
        for (k, v) in extra_headers {
            req = req.header(*k, *v);
        }
        if let Some(payload) = body {
            req = req.json(payload);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| SyncError::Transport(e.to_string()))?;
        let status = resp.status().as_u16();
        let text = resp
            .text()
            .await
            .map_err(|e| SyncError::Transport(e.to_string()))?;

        if !(200..300).contains(&status) {
            return Err(SyncError::from_http(status, &text));
        }
        serde_json::from_str::<Resp>(&text).map_err(SyncError::Serialization)
    }

    async fn send_empty(
        &self,
        method: Method,
        url: &str,
        bearer_token: Option<&str>,
        extra_headers: &[(&str, &str)],
    ) -> Result<(), SyncError> {
        let mut req = self
            .http
            .request(method, url)
            .header("apikey", &self.config.anon_key);

        if let Some(tok) = bearer_token {
            req = req.bearer_auth(tok);
        }
        for (k, v) in extra_headers {
            req = req.header(*k, *v);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| SyncError::Transport(e.to_string()))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let text = resp.text().await.unwrap_or_default();
            return Err(SyncError::from_http(status, &text));
        }
        Ok(())
    }
}

/// Computes lowercase hex SHA-256 of raw bytes.
pub fn compute_sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    hex::encode(digest)
}

/// Builds the RLS-compliant storage key `{owner_id}/{site_id}/{sha256}_{sanitized_filename}`.
pub fn build_storage_path(
    owner_id: Uuid,
    site_id: Uuid,
    sha256: &str,
    filename: &str,
) -> String {
    let base_name = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("upload.csv");
    let sanitized: String = base_name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let final_name = if sanitized.is_empty() {
        "upload.csv".to_string()
    } else {
        sanitized
    };
    format!("{owner_id}/{site_id}/{sha256}_{final_name}")
}

/// Extracts DB metadata and the 48-slot mean daily profile without altering source records.
pub fn extract_dataset_metadata(records: &[ConsumptionRecord]) -> DatasetMetadata {
    let row_count = i32::try_from(records.len()).unwrap_or(i32::MAX);
    let period_start = records.iter().map(|r| r.timestamp.date()).min();
    let period_end = records.iter().map(|r| r.timestamp.date()).max();
    let data_year = period_start.map(|d| d.year() as i16);
    let daily_profile = compute_daily_profile(records, ProfileAggregation::Mean, DayFilter::AllDays);

    DatasetMetadata {
        row_count,
        data_year,
        period_start,
        period_end,
        daily_profile_48: daily_profile.slots_kwh.to_vec(),
    }
}

fn storage_object_url(base_url: &str, storage_path: &str) -> String {
    let encoded_segments: Vec<String> = storage_path
        .split('/')
        .map(|seg| urlencoding::encode(seg).into_owned())
        .collect();
    format!(
        "{base_url}/storage/v1/object/{CONSUMPTION_BUCKET}/{}",
        encoded_segments.join("/")
    )
}

fn guess_content_type(filename: &str) -> &'static str {
    let lower = filename.to_ascii_lowercase();
    if lower.ends_with(".csv") {
        "text/csv"
    } else if lower.ends_with(".xlsx") {
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
    } else if lower.ends_with(".xls") {
        "application/vnd.ms-excel"
    } else {
        "application/octet-stream"
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn ensure_rustls_ring_provider() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}
