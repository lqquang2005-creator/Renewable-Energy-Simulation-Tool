//! DTOs mirroring `supabase/migrations/0001_schema.sql` and bridging `sim-core::models`.

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sim_core::models::{
    AnnualResult, ColumnMapping, FourYearSummary, Offer, OfferSimulationResult,
    OperatingAssumptions, RtsConfig, SimulationParams, SolarVppaConfig, ValidationReport,
    WindVppaConfig,
};
use uuid::Uuid;

pub const CONSUMPTION_BUCKET: &str = "consumption-files";

/// Dataset lifecycle states enforced by DB CHECK constraint.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DatasetStatus {
    Active,
    Archived,
    Draft,
    Superseded,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Customer {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub name: String,
    pub notes: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewCustomer {
    pub name: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct UpdateCustomer {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Site {
    pub id: Uuid,
    pub customer_id: Uuid,
    pub owner_id: Uuid,
    pub name: String,
    pub location: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewSite {
    pub customer_id: Uuid,
    pub name: String,
    #[serde(default)]
    pub location: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct UpdateSite {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConsumptionDataset {
    pub id: Uuid,
    pub site_id: Uuid,
    pub owner_id: Uuid,
    pub version_no: i32,
    pub label: String,
    pub data_year: Option<i16>,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub source_filename: String,
    pub storage_path: String,
    pub file_hash_sha256: String,
    pub row_count: i32,
    pub status: DatasetStatus,
    pub supersedes_dataset_id: Option<Uuid>,
    pub change_reason: Option<String>,
    pub column_mapping_json: ColumnMapping,
    pub validation_report_json: ValidationReport,
    pub daily_profile_48_json: Vec<f64>,
    pub operating_assumptions_json: OperatingAssumptions,
    pub tariff_context_json: Option<serde_json::Value>,
    pub uploaded_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ConsumptionDataset {
    /// Matches the DB rule: only complete (17,520 rows) non-blocking datasets can be simulated/activated.
    pub fn is_simulatable(&self) -> bool {
        self.row_count == 17_520 && !self.validation_report_json.is_blocking
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewConsumptionDataset {
    pub site_id: Uuid,
    pub version_no: i32,
    pub label: String,
    pub data_year: Option<i16>,
    pub period_start: Option<NaiveDate>,
    pub period_end: Option<NaiveDate>,
    pub source_filename: String,
    pub storage_path: String,
    pub file_hash_sha256: String,
    pub row_count: i32,
    pub status: DatasetStatus,
    pub supersedes_dataset_id: Option<Uuid>,
    pub change_reason: Option<String>,
    pub column_mapping_json: ColumnMapping,
    pub validation_report_json: ValidationReport,
    pub daily_profile_48_json: Vec<f64>,
    pub operating_assumptions_json: OperatingAssumptions,
    pub tariff_context_json: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OfferRecord {
    pub id: Uuid,
    pub site_id: Uuid,
    pub owner_id: Uuid,
    pub name: String,
    pub rts_config_json: Option<RtsConfig>,
    pub solar_vppa_config_json: Option<SolarVppaConfig>,
    pub wind_vppa_config_json: Option<WindVppaConfig>,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl OfferRecord {
    pub fn to_sim_offer(&self) -> Offer {
        Offer {
            id: self.id.to_string(),
            name: self.name.clone(),
            rts: self.rts_config_json.clone(),
            solar_vppa: self.solar_vppa_config_json.clone(),
            wind_vppa: self.wind_vppa_config_json.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewOfferRecord {
    pub site_id: Uuid,
    pub name: String,
    pub rts_config_json: Option<RtsConfig>,
    pub solar_vppa_config_json: Option<SolarVppaConfig>,
    pub wind_vppa_config_json: Option<WindVppaConfig>,
}

impl NewOfferRecord {
    pub fn from_sim_offer(site_id: Uuid, offer: &Offer) -> Self {
        Self {
            site_id,
            name: offer.name.clone(),
            rts_config_json: offer.rts.clone(),
            solar_vppa_config_json: offer.solar_vppa.clone(),
            wind_vppa_config_json: offer.wind_vppa.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OfferPatch {
    pub name: String,
    pub rts_config_json: Option<RtsConfig>,
    pub solar_vppa_config_json: Option<SolarVppaConfig>,
    pub wind_vppa_config_json: Option<WindVppaConfig>,
}

impl OfferPatch {
    pub fn from_sim_offer(offer: &Offer) -> Self {
        Self {
            name: offer.name.clone(),
            rts_config_json: offer.rts.clone(),
            solar_vppa_config_json: offer.solar_vppa.clone(),
            wind_vppa_config_json: offer.wind_vppa.clone(),
        }
    }
}

/// Compact annual metrics stored in `simulation_runs.annual_results_json`
/// without the 17,520-row `intervals` trace.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnnualResultSummary {
    pub year: u16,
    pub gross_consumption_kwh: f64,
    pub dw_production_kwh: f64,
    pub net_consumption_kwh: f64,
    pub vppa_production_kwh: f64,
    pub matched_kwh: f64,
    pub matching_pct: f64,
    pub vppa_recs: f64,
    pub dw_recs: f64,
    pub total_recs: f64,
    pub vppa_fulfillment_pct: f64,
    pub dw_fulfillment_pct: f64,
    pub total_fulfillment_pct: f64,
    pub gross_retail_cost_usd: f64,
    pub net_retail_cost_usd: f64,
    pub dppa_cost_usd: f64,
    pub vppa_savings_usd: f64,
    pub rts_savings_usd: f64,
    pub total_savings_usd: f64,
    pub cost_per_vppa_rec_usd: Option<f64>,
    pub cost_per_total_rec_usd: Option<f64>,
    pub change_in_total_electricity_cost_pct: Option<f64>,
    pub change_in_vppa_electricity_cost_pct: Option<f64>,
}

impl From<&AnnualResult> for AnnualResultSummary {
    fn from(a: &AnnualResult) -> Self {
        Self {
            year: a.year,
            gross_consumption_kwh: a.gross_consumption_kwh,
            dw_production_kwh: a.dw_production_kwh,
            net_consumption_kwh: a.net_consumption_kwh,
            vppa_production_kwh: a.vppa_production_kwh,
            matched_kwh: a.matched_kwh,
            matching_pct: a.matching_pct,
            vppa_recs: a.vppa_recs,
            dw_recs: a.dw_recs,
            total_recs: a.total_recs,
            vppa_fulfillment_pct: a.vppa_fulfillment_pct,
            dw_fulfillment_pct: a.dw_fulfillment_pct,
            total_fulfillment_pct: a.total_fulfillment_pct,
            gross_retail_cost_usd: a.gross_retail_cost_usd,
            net_retail_cost_usd: a.net_retail_cost_usd,
            dppa_cost_usd: a.dppa_cost_usd,
            vppa_savings_usd: a.vppa_savings_usd,
            rts_savings_usd: a.rts_savings_usd,
            total_savings_usd: a.total_savings_usd,
            cost_per_vppa_rec_usd: a.cost_per_vppa_rec_usd,
            cost_per_total_rec_usd: a.cost_per_total_rec_usd,
            change_in_total_electricity_cost_pct: a.change_in_total_electricity_cost_pct,
            change_in_vppa_electricity_cost_pct: a.change_in_vppa_electricity_cost_pct,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SimulationRunRecord {
    pub id: Uuid,
    pub site_id: Uuid,
    pub offer_id: Uuid,
    pub consumption_dataset_id: Uuid,
    pub owner_id: Uuid,
    pub vwem_bundle_version: String,
    pub simulation_params_json: SimulationParams,
    pub annual_results_json: Vec<AnnualResultSummary>,
    pub four_year_summary_json: FourYearSummary,
    pub warnings_json: Vec<String>,
    pub run_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct NewSimulationRun {
    pub site_id: Uuid,
    pub offer_id: Uuid,
    pub consumption_dataset_id: Uuid,
    pub vwem_bundle_version: String,
    pub simulation_params_json: SimulationParams,
    pub annual_results_json: Vec<AnnualResultSummary>,
    pub four_year_summary_json: FourYearSummary,
    pub warnings_json: Vec<String>,
}

impl NewSimulationRun {
    /// Builds a Postgres-ready run snapshot from `OfferSimulationResult`,
    /// automatically stripping out the heavy 17,520-row `intervals` vectors.
    pub fn from_simulation_result(
        site_id: Uuid,
        offer_id: Uuid,
        consumption_dataset_id: Uuid,
        vwem_bundle_version: impl Into<String>,
        params: &SimulationParams,
        result: &OfferSimulationResult,
    ) -> Self {
        let annual_results_json = result
            .annual
            .iter()
            .map(AnnualResultSummary::from)
            .collect();
        Self {
            site_id,
            offer_id,
            consumption_dataset_id,
            vwem_bundle_version: vwem_bundle_version.into(),
            simulation_params_json: params.clone(),
            annual_results_json,
            four_year_summary_json: result.summary.clone(),
            warnings_json: result.warnings.clone(),
        }
    }
}
