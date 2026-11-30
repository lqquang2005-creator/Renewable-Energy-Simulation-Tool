//! Cross-platform async bridge between `egui` UI frames and `sim_sync::SupabaseClient`.

use std::future::Future;
use std::sync::{Arc, Mutex};

use sim_core::models::{
    ColumnMapping, ConsumptionRecord, Offer, OfferSimulationResult, OperatingAssumptions,
    SimulationParams, ValidationReport,
};
use sim_sync::{
    compute_sha256_hex, AuthSession, ConsumptionDataset, Customer, LocalFileCache, NewCustomer,
    NewOfferRecord, NewSimulationRun, NewSite, OfferPatch, OfferRecord, SimulationRunRecord, Site,
    SupabaseClient, SyncError, UpdateCustomer,
};
use uuid::Uuid;

pub const VWEM_BUNDLE_VERSION: &str = "vwem_2022_2025_v1";

#[derive(Debug)]
pub enum SyncEvent {
    SessionRefreshed(AuthSession),
    SignedIn(AuthSession),
    SignedOut,
    CustomersLoaded(Vec<Customer>),
    CustomerCreated(Customer),
    CustomerUpdated(Customer),
    CustomerDeleted(Uuid),
    SitesLoaded {
        customer_id: Uuid,
        sites: Vec<Site>,
    },
    SiteCreated(Site),
    SiteBundleLoaded {
        site_id: Uuid,
        datasets: Vec<ConsumptionDataset>,
        offers: Vec<OfferRecord>,
        runs: Vec<SimulationRunRecord>,
    },
    DatasetUploaded {
        dataset: ConsumptionDataset,
        duplicate_warning: Option<String>,
    },
    DatasetActivated(ConsumptionDataset),
    DatasetSuperseded(ConsumptionDataset),
    DatasetBytesLoaded {
        dataset: ConsumptionDataset,
        bytes: Vec<u8>,
    },
    OffersSaved {
        saved: Vec<OfferRecord>,
        /// `(local_offer_index, saved_record)`
        mapped: Vec<(usize, OfferRecord)>,
    },
    RunsSaved(Vec<SimulationRunRecord>),
    Error(String),
}

pub type SyncQueue = Arc<Mutex<Vec<SyncEvent>>>;

fn push_event(queue: &SyncQueue, ctx: &egui::Context, ev: SyncEvent) {
    if let Ok(mut guard) = queue.lock() {
        guard.push(ev);
    }
    ctx.request_repaint();
}

#[cfg(not(target_arch = "wasm32"))]
fn runtime() -> &'static tokio::runtime::Runtime {
    static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("Failed to initialize tokio runtime")
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub fn spawn_sync<F>(queue: SyncQueue, ctx: egui::Context, fut: F)
where
    F: Future<Output = ()> + Send + 'static,
{
    let _ = ctx;
    let _ = queue;
    runtime().spawn(fut);
}

#[cfg(target_arch = "wasm32")]
pub fn spawn_sync<F>(_queue: SyncQueue, _ctx: egui::Context, fut: F)
where
    F: Future<Output = ()> + 'static,
{
    wasm_bindgen_futures::spawn_local(fut);
}

async fn ensure_session(
    client: &SupabaseClient,
    session: &mut AuthSession,
    queue: &SyncQueue,
    ctx: &egui::Context,
) -> Result<(), SyncError> {
    let old_token = session.access_token.clone();
    client.ensure_valid_session(session).await?;
    if session.access_token != old_token {
        #[cfg(not(target_arch = "wasm32"))]
        if let Ok(path) = sim_sync::auth::default_session_path() {
            let _ = sim_sync::auth::save_session_to_disk(&path, session);
        }
        push_event(queue, ctx, SyncEvent::SessionRefreshed(session.clone()));
    }
    Ok(())
}

pub fn run_sign_in(
    client: Arc<SupabaseClient>,
    queue: SyncQueue,
    ctx: egui::Context,
    email: String,
    password: String,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        match client.sign_in_with_password(&email, &password).await {
            Ok(session) => {
                #[cfg(not(target_arch = "wasm32"))]
                if let Ok(path) = sim_sync::auth::default_session_path() {
                    let _ = sim_sync::auth::save_session_to_disk(&path, &session);
                }
                push_event(&queue, &ctx, SyncEvent::SignedIn(session));
            }
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(format!("Sign in failed: {e}"))),
        }
    });
}

pub fn run_sign_out(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        let _ = ensure_session(&client, &mut session, &queue, &ctx).await;
        let _ = client.sign_out(&session).await;
        #[cfg(not(target_arch = "wasm32"))]
        if let Ok(path) = sim_sync::auth::default_session_path() {
            let _ = sim_sync::auth::clear_session_on_disk(&path);
        }
        push_event(&queue, &ctx, SyncEvent::SignedOut);
    });
}

pub fn run_load_customers(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        match client.list_customers(&session).await {
            Ok(customers) => push_event(&queue, &ctx, SyncEvent::CustomersLoaded(customers)),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(e.to_string())),
        }
    });
}

pub fn run_create_customer(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    name: String,
    notes: String,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        match client
            .create_customer(&session, &NewCustomer { name, notes })
            .await
        {
            Ok(customer) => push_event(&queue, &ctx, SyncEvent::CustomerCreated(customer)),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(e.to_string())),
        }
    });
}

pub fn run_update_customer(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    customer_id: Uuid,
    name: String,
    notes: String,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        let patch = UpdateCustomer {
            name: Some(name),
            notes: Some(notes),
        };
        match client.update_customer(&session, customer_id, &patch).await {
            Ok(customer) => push_event(&queue, &ctx, SyncEvent::CustomerUpdated(customer)),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(e.to_string())),
        }
    });
}

pub fn run_delete_customer(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    customer_id: Uuid,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        match client.delete_customer_cascade(&session, customer_id).await {
            Ok(()) => push_event(&queue, &ctx, SyncEvent::CustomerDeleted(customer_id)),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(format!("Delete customer failed: {e}"))),
        }
    });
}

pub fn run_load_sites(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    customer_id: Uuid,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        match client.list_sites(&session, customer_id).await {
            Ok(sites) => push_event(
                &queue,
                &ctx,
                SyncEvent::SitesLoaded { customer_id, sites },
            ),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(e.to_string())),
        }
    });
}

pub fn run_create_site(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    customer_id: Uuid,
    name: String,
    location: String,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        match client
            .create_site(
                &session,
                &NewSite {
                    customer_id,
                    name,
                    location,
                },
            )
            .await
        {
            Ok(site) => push_event(&queue, &ctx, SyncEvent::SiteCreated(site)),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(e.to_string())),
        }
    });
}

pub fn run_load_site_bundle(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    site_id: Uuid,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        let datasets = match client.list_datasets(&session, site_id).await {
            Ok(d) => d,
            Err(e) => {
                push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
                return;
            }
        };
        let offers = match client.list_offers(&session, site_id).await {
            Ok(o) => o,
            Err(e) => {
                push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
                return;
            }
        };
        let runs = match client.list_simulation_runs(&session, site_id, None).await {
            Ok(r) => r,
            Err(e) => {
                push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
                return;
            }
        };
        push_event(
            &queue,
            &ctx,
            SyncEvent::SiteBundleLoaded {
                site_id,
                datasets,
                offers,
                runs,
            },
        );
    });
}

#[allow(clippy::too_many_arguments)]
pub fn run_upload_dataset(
    client: Arc<SupabaseClient>,
    cache: Option<Arc<LocalFileCache>>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    site_id: Uuid,
    label: String,
    source_filename: String,
    raw_bytes: Vec<u8>,
    records: Vec<ConsumptionRecord>,
    mapping: ColumnMapping,
    report: ValidationReport,
    assumptions: OperatingAssumptions,
    supersedes_dataset_id: Option<Uuid>,
    change_reason: Option<String>,
    activate_after_upload: bool,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        let sha256 = compute_sha256_hex(&raw_bytes);
        let duplicate_warning = match client.find_duplicate_dataset(&session, site_id, &sha256).await
        {
            Ok(Some(existing)) => Some(format!(
                "Note: Identical file hash already exists on this site as v{} ('{}'). Uploaded new snapshot as requested.",
                existing.version_no, existing.label
            )),
            _ => None,
        };

        let result = client
            .upload_and_create_dataset(
                &session,
                site_id,
                label,
                &source_filename,
                &raw_bytes,
                &records,
                mapping,
                report,
                assumptions,
                None,
                supersedes_dataset_id,
                change_reason,
                activate_after_upload,
                cache.as_deref(),
            )
            .await;

        match result {
            Ok(dataset) => {
                if let Some(prev_id) = supersedes_dataset_id {
                    let _ = client
                        .mark_dataset_superseded(
                            &session,
                            prev_id,
                            dataset.change_reason.as_deref(),
                        )
                        .await;
                }
                push_event(
                    &queue,
                    &ctx,
                    SyncEvent::DatasetUploaded {
                        dataset,
                        duplicate_warning,
                    },
                );
            }
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(format!("Upload failed: {e}"))),
        }
    });
}

pub fn run_activate_dataset(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    dataset_id: Uuid,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        match client.activate_dataset(&session, dataset_id).await {
            Ok(dataset) => push_event(&queue, &ctx, SyncEvent::DatasetActivated(dataset)),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(e.to_string())),
        }
    });
}

pub fn run_mark_superseded(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    dataset_id: Uuid,
    reason: Option<String>,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        match client
            .mark_dataset_superseded(&session, dataset_id, reason.as_deref())
            .await
        {
            Ok(dataset) => push_event(&queue, &ctx, SyncEvent::DatasetSuperseded(dataset)),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(e.to_string())),
        }
    });
}

pub fn run_load_dataset_bytes(
    client: Arc<SupabaseClient>,
    cache: Option<Arc<LocalFileCache>>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    dataset: ConsumptionDataset,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        let res = match cache.as_deref() {
            Some(c) => {
                client
                    .download_consumption_file_cached(
                        &session,
                        c,
                        &dataset.file_hash_sha256,
                        &dataset.storage_path,
                    )
                    .await
            }
            None => {
                client
                    .download_consumption_file(&session, &dataset.storage_path)
                    .await
            }
        };
        match res {
            Ok(bytes) => push_event(
                &queue,
                &ctx,
                SyncEvent::DatasetBytesLoaded { dataset, bytes },
            ),
            Err(e) => push_event(&queue, &ctx, SyncEvent::Error(format!("Download failed: {e}"))),
        }
    });
}

pub fn run_save_offers(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    site_id: Uuid,
    items: Vec<(usize, Option<Uuid>, Option<i32>, Offer)>,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        let mut mapped = Vec::with_capacity(items.len());
        for (idx, cloud_id, cloud_version, offer) in items {
            let saved = match (cloud_id, cloud_version) {
                (Some(id), Some(ver)) => {
                    let patch = OfferPatch::from_sim_offer(&offer);
                    client
                        .update_offer_checked(&session, id, ver, &patch)
                        .await
                }
                _ => {
                    let new_offer = NewOfferRecord::from_sim_offer(site_id, &offer);
                    client.create_offer(&session, &new_offer).await
                }
            };
            match saved {
                Ok(rec) => mapped.push((idx, rec)),
                Err(e) => {
                    push_event(&queue, &ctx, SyncEvent::Error(format!("Save offer '{}': {e}", offer.name)));
                    return;
                }
            }
        }
        let saved = mapped.iter().map(|(_, r)| r.clone()).collect();
        push_event(&queue, &ctx, SyncEvent::OffersSaved { saved, mapped });
    });
}

pub fn run_save_simulation_runs(
    client: Arc<SupabaseClient>,
    mut session: AuthSession,
    queue: SyncQueue,
    ctx: egui::Context,
    site_id: Uuid,
    dataset_id: Uuid,
    params: SimulationParams,
    runs: Vec<(Uuid, OfferSimulationResult)>,
) {
    spawn_sync(queue.clone(), ctx.clone(), async move {
        if let Err(e) = ensure_session(&client, &mut session, &queue, &ctx).await {
            push_event(&queue, &ctx, SyncEvent::Error(e.to_string()));
            return;
        }
        let mut saved_runs = Vec::with_capacity(runs.len());
        for (offer_id, result) in runs {
            let new_run = NewSimulationRun::from_simulation_result(
                site_id,
                offer_id,
                dataset_id,
                VWEM_BUNDLE_VERSION,
                &params,
                &result,
            );
            match client.create_simulation_run(&session, &new_run).await {
                Ok(rec) => saved_runs.push(rec),
                Err(e) => {
                    push_event(
                        &queue,
                        &ctx,
                        SyncEvent::Error(format!("Save run '{}': {e}", result.offer_name)),
                    );
                    return;
                }
            }
        }
        push_event(&queue, &ctx, SyncEvent::RunsSaved(saved_runs));
    });
}
