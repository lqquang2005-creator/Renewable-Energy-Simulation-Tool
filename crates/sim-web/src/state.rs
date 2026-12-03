//! Application state, offer drafts, file I/O helpers, cloud sync state, and CSV export builders.

use std::sync::{Arc, Mutex};

use sim_core::engine::simulate_offer;
use sim_core::models::{
    ColumnMapping, ConsumptionRecord, DetectedColumns, ExistingRtsStatus, LunchPattern, Offer,
    OfferSimulationResult, OperatingAssumptions, RtsConfig, ShiftCount, SimulationParams,
    SolarVppaConfig, StandardDatasets, StrikePriceMode, ValidationReport, WindVppaConfig,
};
use sim_core::parser::{
    detect_columns, parse_and_validate, read_csv_table, read_xlsx_table, ParsedTable,
};
use sim_core::profile::{compute_daily_profile, DailyProfile, DayFilter, ProfileAggregation};
use sim_sync::{
    AuthSession, ConsumptionDataset, Customer, LocalFileCache, OfferRecord, SimulationRunRecord,
    Site, SupabaseClient, SupabaseConfig,
};
use uuid::Uuid;

use crate::prefs::{load_ui_prefs, save_ui_prefs, UiPreferences};
use crate::sync_bridge::{
    run_load_customers, run_load_site_bundle, run_load_sites, run_save_offers,
    run_save_simulation_runs, SyncEvent, SyncQueue,
};
use crate::theme::{apply_theme_mode, configure_styles, install_fonts};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppTab {
    ProjectsCloud,
    ImportProfile,
    OffersParams,
    ResultsExport,
    AuditTrace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SiteSubTab {
    Datasets,
    Offers,
    RunHistory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrikeModeUi {
    FixedVndPerKwh,
    FixedCentsPerKwh,
    DiscountFromRetailPct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DonutMode {
    LoadMix,
    RecMix,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditStatusFilter {
    All,
    Surplus,
    Deficit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatasetStatusFilter {
    All,
    Active,
    Draft,
    Archived,
}

#[derive(Debug, Clone)]
pub struct OfferDraft {
    pub id: String,
    pub cloud_id: Option<Uuid>,
    pub cloud_version: Option<i32>,
    pub name: String,
    pub selected_for_export: bool,

    pub rts_enabled: bool,
    pub rts_size_mwp: f64,
    pub rts_use_annual_override: bool,
    pub rts_tariff_cents: f64,
    pub rts_annual_override_usd: f64,

    pub solar_enabled: bool,
    pub solar_size_mwp: f64,
    pub solar_strike_mode: StrikeModeUi,
    pub solar_strike_value: f64,

    pub wind_enabled: bool,
    pub wind_size_mw: f64,
    pub wind_strike_mode: StrikeModeUi,
    pub wind_strike_value: f64,
}

impl OfferDraft {
    pub fn default_solar(idx: usize) -> Self {
        Self {
            id: format!("offer-{idx}"),
            cloud_id: None,
            cloud_version: None,
            name: format!("Offer {idx} — Solar vPPA + RTS"),
            selected_for_export: true,
            rts_enabled: true,
            rts_size_mwp: 0.6,
            rts_use_annual_override: true,
            rts_tariff_cents: 4.93,
            rts_annual_override_usd: 10_896.0,
            solar_enabled: true,
            solar_size_mwp: 1.0,
            solar_strike_mode: StrikeModeUi::FixedVndPerKwh,
            solar_strike_value: 1_100.0,
            wind_enabled: false,
            wind_size_mw: 2.0,
            wind_strike_mode: StrikeModeUi::DiscountFromRetailPct,
            wind_strike_value: 27.0,
        }
    }

    pub fn from_offer_record(rec: &OfferRecord) -> Self {
        let (rts_enabled, rts_size_mwp, rts_use_annual_override, rts_tariff_cents, rts_annual_override_usd) =
            match &rec.rts_config_json {
                Some(rts) => (
                    true,
                    rts.size_mwp,
                    rts.annual_savings_override_usd.is_some(),
                    rts.tariff_cents_per_kwh.unwrap_or(4.93),
                    rts.annual_savings_override_usd.unwrap_or(0.0),
                ),
                None => (false, 0.6, false, 4.93, 0.0),
            };

        let (solar_enabled, solar_size_mwp, solar_strike_mode, solar_strike_value) =
            match &rec.solar_vppa_config_json {
                Some(s) => {
                    let (mode, val) = from_strike_mode(s.strike_price);
                    (true, s.size_mwp, mode, val)
                }
                None => (false, 1.0, StrikeModeUi::FixedVndPerKwh, 1_100.0),
            };

        let (wind_enabled, wind_size_mw, wind_strike_mode, wind_strike_value) =
            match &rec.wind_vppa_config_json {
                Some(w) => {
                    let (mode, val) = from_strike_mode(w.strike_price);
                    (true, w.size_mw, mode, val)
                }
                None => (false, 2.0, StrikeModeUi::DiscountFromRetailPct, 27.0),
            };

        Self {
            id: rec.id.to_string(),
            cloud_id: Some(rec.id),
            cloud_version: Some(rec.version),
            name: rec.name.clone(),
            selected_for_export: true,
            rts_enabled,
            rts_size_mwp,
            rts_use_annual_override,
            rts_tariff_cents,
            rts_annual_override_usd,
            solar_enabled,
            solar_size_mwp,
            solar_strike_mode,
            solar_strike_value,
            wind_enabled,
            wind_size_mw,
            wind_strike_mode,
            wind_strike_value,
        }
    }

    pub fn to_offer(&self) -> Offer {
        let rts = if self.rts_enabled {
            Some(RtsConfig {
                size_mwp: self.rts_size_mwp.max(0.0),
                tariff_cents_per_kwh: if self.rts_use_annual_override {
                    None
                } else {
                    Some(self.rts_tariff_cents)
                },
                annual_savings_override_usd: if self.rts_use_annual_override {
                    Some(self.rts_annual_override_usd)
                } else {
                    None
                },
            })
        } else {
            None
        };

        let solar_vppa = if self.solar_enabled {
            Some(SolarVppaConfig {
                size_mwp: self.solar_size_mwp.max(0.0),
                strike_price: to_strike_mode(self.solar_strike_mode, self.solar_strike_value),
            })
        } else {
            None
        };

        let wind_vppa = if self.wind_enabled {
            Some(WindVppaConfig {
                size_mw: self.wind_size_mw.max(0.0),
                strike_price: to_strike_mode(self.wind_strike_mode, self.wind_strike_value),
            })
        } else {
            None
        };

        Offer {
            id: self.id.clone(),
            name: self.name.clone(),
            rts,
            solar_vppa,
            wind_vppa,
        }
    }
}

fn to_strike_mode(mode: StrikeModeUi, val: f64) -> StrikePriceMode {
    match mode {
        StrikeModeUi::FixedVndPerKwh => StrikePriceMode::FixedVndPerKwh(val),
        StrikeModeUi::FixedCentsPerKwh => StrikePriceMode::FixedCentsPerKwh(val),
        StrikeModeUi::DiscountFromRetailPct => StrikePriceMode::DiscountFromRetail(val / 100.0),
    }
}

fn from_strike_mode(mode: StrikePriceMode) -> (StrikeModeUi, f64) {
    match mode {
        StrikePriceMode::FixedVndPerKwh(v) => (StrikeModeUi::FixedVndPerKwh, v),
        StrikePriceMode::FixedCentsPerKwh(v) => (StrikeModeUi::FixedCentsPerKwh, v),
        StrikePriceMode::DiscountFromRetail(f) => (StrikeModeUi::DiscountFromRetailPct, f * 100.0),
    }
}

pub struct EnergySimApp {
    pub active_tab: AppTab,
    pub datasets: StandardDatasets,
    pub dataset_error: Option<String>,

    // Import & validation state
    pub pending_upload: Arc<Mutex<Option<(String, Vec<u8>)>>>,
    pub uploaded_filename: Option<String>,
    pub uploaded_bytes: Option<Vec<u8>>,
    pub raw_table: Option<ParsedTable>,
    pub detected_columns: Option<DetectedColumns>,
    pub mapping: ColumnMapping,
    pub records: Vec<ConsumptionRecord>,
    pub validation_report: Option<ValidationReport>,
    pub parse_error: Option<String>,

    // Profile state
    pub profile_agg: ProfileAggregation,
    pub profile_day_filter: DayFilter,
    pub profile_overlay_weekday_sun: bool,
    pub daily_profile: Option<DailyProfile>,
    pub weekday_profile: Option<DailyProfile>,
    pub sunday_profile: Option<DailyProfile>,

    // Operating assumptions
    pub assumptions: OperatingAssumptions,

    // Offers & simulation parameters
    pub sim_params: SimulationParams,
    pub offer_drafts: Vec<OfferDraft>,
    pub selected_offer_idx: usize,
    pub next_offer_idx: usize,

    // Results
    pub results: Vec<OfferSimulationResult>,
    pub selected_result_idx: usize,
    pub results_donut_mode: DonutMode,
    pub sim_error: Option<String>,
    pub audit_year_idx: usize,
    pub audit_page: usize,
    pub audit_status_filter: AuditStatusFilter,
    pub audit_slot_filter: String,

    // Supabase Cloud sync state
    pub sync_client: Option<Arc<SupabaseClient>>,
    pub sync_config_error: Option<String>,
    pub file_cache: Option<Arc<LocalFileCache>>,
    pub sync_queue: SyncQueue,
    pub session: Option<AuthSession>,
    pub login_email: String,
    pub login_password: String,
    pub sync_busy: Option<String>,
    pub sync_status: Option<(bool, String)>,

    pub customers: Vec<Customer>,
    pub selected_customer_id: Option<Uuid>,
    pub sites: Vec<Site>,
    pub selected_site_id: Option<Uuid>,
    pub cloud_datasets: Vec<ConsumptionDataset>,
    pub selected_dataset_id: Option<Uuid>,
    pub loaded_dataset_id: Option<Uuid>,
    pub compare_dataset_id: Option<Uuid>,
    pub cloud_offers: Vec<OfferRecord>,
    pub simulation_runs: Vec<SimulationRunRecord>,

    // Cloud forms & 2-column workspace UI state
    pub customer_search: String,
    pub show_new_customer_form: bool,
    pub new_customer_name: String,
    pub new_customer_notes: String,
    pub editing_customer: Option<(Uuid, String, String)>,
    pub confirm_delete_customer: Option<(Uuid, String)>,
    pub show_new_site_form: bool,
    pub new_site_name: String,
    pub new_site_location: String,
    pub site_subtab: SiteSubTab,
    pub upload_label: String,
    pub upload_change_reason: String,
    pub upload_supersedes_id: Option<Uuid>,
    pub upload_activate_now: bool,
    pub dataset_status_filter: DatasetStatusFilter,

    // UI theme & shell preferences
    pub ui_prefs: UiPreferences,
    pub show_shortcuts_modal: bool,
}

impl EnergySimApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::init_with_ctx(&cc.egui_ctx, true)
    }

    pub(crate) fn init_with_ctx(ctx: &egui::Context, restore_session: bool) -> Self {
        let (datasets, dataset_error) = match StandardDatasets::load_embedded() {
            Ok(ds) => (ds, None),
            Err(e) => (
                StandardDatasets {
                    vwem_2022_cents: vec![],
                    vwem_2023_cents: vec![],
                    vwem_2024_cents: vec![],
                    vwem_2025_cents: vec![],
                    dw_1mwp_kwh: vec![],
                    solar_1mwp_kwh: vec![],
                    windspeed_ms: vec![],
                    wind_power_curve_1mw: vec![],
                    retail_tou_mon_sat_cents: [0.0; 48],
                    retail_tou_sun_cents: [0.0; 48],
                },
                Some(e),
            ),
        };

        let (sync_client, sync_config_error) = match SupabaseConfig::from_env() {
            Ok(cfg) => match SupabaseClient::new(cfg) {
                Ok(client) => (Some(Arc::new(client)), None),
                Err(e) => (None, Some(e.to_string())),
            },
            Err(e) => (None, Some(e.to_string())),
        };

        let file_cache = LocalFileCache::new_default().ok().map(Arc::new);
        let sync_queue: SyncQueue = Arc::new(Mutex::new(Vec::new()));

        #[cfg(not(target_arch = "wasm32"))]
        let mut session = if restore_session {
            sim_sync::auth::default_session_path()
                .ok()
                .and_then(|p| sim_sync::auth::load_session_from_disk(&p).ok().flatten())
        } else {
            None
        };
        #[cfg(target_arch = "wasm32")]
        let mut session: Option<AuthSession> = None;

        let mut initial_busy = None;
        if restore_session {
            if let (Some(client), Some(sess)) = (&sync_client, &mut session) {
                // Kick off initial customer fetch using restored Linux session
                initial_busy = Some("Restoring cloud workspace...".to_string());
                run_load_customers(
                    client.clone(),
                    sess.clone(),
                    sync_queue.clone(),
                    ctx.clone(),
                );
            }
        }

        let ui_prefs = if restore_session {
            load_ui_prefs()
        } else {
            UiPreferences::default()
        };
        install_fonts(ctx);
        configure_styles(ctx, ui_prefs.theme_mode);

        let initial_tab = if sync_config_error.is_some() {
            AppTab::ImportProfile
        } else {
            AppTab::ProjectsCloud
        };

        Self {
            active_tab: initial_tab,
            datasets,
            dataset_error,
            pending_upload: Arc::new(Mutex::new(None)),
            uploaded_filename: None,
            uploaded_bytes: None,
            raw_table: None,
            detected_columns: None,
            mapping: ColumnMapping {
                timestamp_col: String::new(),
                consumption_col: String::new(),
                time_col: None,
            },
            records: Vec::new(),
            validation_report: None,
            parse_error: None,
            profile_agg: ProfileAggregation::Mean,
            profile_day_filter: DayFilter::AllDays,
            profile_overlay_weekday_sun: false,
            daily_profile: None,
            weekday_profile: None,
            sunday_profile: None,
            assumptions: OperatingAssumptions {
                operating_days_per_year: 300,
                shift_count: ShiftCount::Three,
                lunch_pattern: LunchPattern::NoSignificantChange,
                existing_rts_status: ExistingRtsStatus::Unknown,
            },
            sim_params: SimulationParams::default(),
            offer_drafts: vec![OfferDraft::default_solar(1)],
            selected_offer_idx: 0,
            next_offer_idx: 2,
            results: Vec::new(),
            selected_result_idx: 0,
            results_donut_mode: DonutMode::LoadMix,
            sim_error: None,
            audit_year_idx: 0,
            audit_page: 0,
            audit_status_filter: AuditStatusFilter::All,
            audit_slot_filter: String::new(),

            sync_client,
            sync_config_error,
            file_cache,
            sync_queue,
            session,
            login_email: String::new(),
            login_password: String::new(),
            sync_busy: initial_busy,
            sync_status: None,
            customers: Vec::new(),
            selected_customer_id: None,
            sites: Vec::new(),
            selected_site_id: None,
            cloud_datasets: Vec::new(),
            selected_dataset_id: None,
            loaded_dataset_id: None,
            compare_dataset_id: None,
            cloud_offers: Vec::new(),
            simulation_runs: Vec::new(),
            customer_search: String::new(),
            show_new_customer_form: false,
            new_customer_name: String::new(),
            new_customer_notes: String::new(),
            editing_customer: None,
            confirm_delete_customer: None,
            show_new_site_form: false,
            new_site_name: String::new(),
            new_site_location: String::new(),
            site_subtab: SiteSubTab::Datasets,
            upload_label: String::new(),
            upload_change_reason: String::new(),
            upload_supersedes_id: None,
            upload_activate_now: true,
            dataset_status_filter: DatasetStatusFilter::All,
            ui_prefs,
            show_shortcuts_modal: false,
        }
    }

    pub fn load_uploaded_bytes(&mut self, filename: String, bytes: &[u8]) {
        self.parse_error = None;
        self.results.clear();
        let lower = filename.to_ascii_lowercase();
        let parsed = if lower.ends_with(".csv") {
            read_csv_table(bytes)
        } else {
            read_xlsx_table(bytes, None)
        };

        match parsed {
            Ok(table) => {
                let detected = detect_columns(&table);
                let ts_col = detected
                    .timestamp_candidates
                    .first()
                    .cloned()
                    .or_else(|| table.headers.first().cloned())
                    .unwrap_or_default();
                let cons_col = detected
                    .consumption_candidates
                    .first()
                    .cloned()
                    .or_else(|| table.headers.get(1).cloned())
                    .unwrap_or_default();
                let time_col = table
                    .headers
                    .iter()
                    .find(|h| {
                        let l = h.trim().to_ascii_lowercase();
                        l == "time" || l == "time_slot"
                    })
                    .cloned();

                self.mapping = ColumnMapping {
                    timestamp_col: ts_col,
                    consumption_col: cons_col,
                    time_col,
                };
                self.uploaded_filename = Some(filename);
                self.uploaded_bytes = Some(bytes.to_vec());
                self.loaded_dataset_id = None;
                self.raw_table = Some(table);
                self.detected_columns = Some(detected);
                self.revalidate_and_recompute_profile();
            }
            Err(e) => {
                self.parse_error = Some(e.to_string());
                self.uploaded_bytes = None;
                self.raw_table = None;
                self.records.clear();
                self.validation_report = None;
                self.daily_profile = None;
            }
        }
    }

    pub fn load_sample_di(&mut self) {
        let sample = include_str!("../../sim-core/tests/fixtures/di_consumption.csv");
        self.load_uploaded_bytes("sample_DI_consumption.csv".to_string(), sample.as_bytes());
        self.sim_params.consumption_inflator = 1.3;
        self.sim_params.retail_price_inflator = 1.05;
        self.offer_drafts = vec![OfferDraft::default_solar(1)];
        self.selected_offer_idx = 0;
        self.next_offer_idx = 2;
    }

    /// Reads the first dropped `.csv`/`.xlsx`/`.xls` file (Wasm bytes or native path) and loads it.
    pub fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            if let Some(bytes) = &file.bytes {
                let name = if file.name.is_empty() {
                    "dropped_file.csv".to_string()
                } else {
                    file.name.clone()
                };
                self.load_uploaded_bytes(name, bytes);
                self.active_tab = AppTab::ImportProfile;
                return;
            }
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(path) = &file.path {
                if let Ok(bytes) = std::fs::read(path) {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| "dropped_file.csv".to_string());
                    self.load_uploaded_bytes(name, &bytes);
                    self.active_tab = AppTab::ImportProfile;
                    return;
                }
            }
        }
    }

    pub fn revalidate_and_recompute_profile(&mut self) {
        let (Some(table), Some(filename)) = (&self.raw_table, &self.uploaded_filename) else {
            return;
        };
        match parse_and_validate(table, &self.mapping, filename) {
            Ok((records, report)) => {
                self.records = records;
                self.validation_report = Some(report);
                self.parse_error = None;
                self.recompute_profile();
            }
            Err(e) => {
                self.parse_error = Some(e.to_string());
                self.records.clear();
                self.validation_report = None;
                self.daily_profile = None;
            }
        }
    }

    pub fn recompute_profile(&mut self) {
        if self.records.is_empty() {
            self.daily_profile = None;
            self.weekday_profile = None;
            self.sunday_profile = None;
            return;
        }
        self.daily_profile = Some(compute_daily_profile(
            &self.records,
            self.profile_agg,
            self.profile_day_filter,
        ));
        self.weekday_profile = Some(compute_daily_profile(
            &self.records,
            self.profile_agg,
            DayFilter::WeekdayOnly,
        ));
        self.sunday_profile = Some(compute_daily_profile(
            &self.records,
            self.profile_agg,
            DayFilter::SundayOnly,
        ));
    }

    pub fn run_simulations(&mut self) {
        self.sim_error = None;
        self.results.clear();

        if let Some(report) = &self.validation_report {
            if report.is_blocking {
                self.sim_error = Some(
                    "Cannot run simulation while blocking validation errors exist.".to_string(),
                );
                return;
            }
        } else {
            self.sim_error = Some("Please upload and validate a consumption file first.".to_string());
            return;
        }

        for draft in &self.offer_drafts {
            let offer = draft.to_offer();
            match simulate_offer(&self.records, &offer, &self.sim_params, &self.datasets, true) {
                Ok(res) => self.results.push(res),
                Err(e) => {
                    self.sim_error = Some(format!("Offer '{}': {e}", offer.name));
                    return;
                }
            }
        }

        self.selected_result_idx = 0;
        self.audit_year_idx = 0;
        self.audit_page = 0;
        self.active_tab = AppTab::ResultsExport;
    }

    pub fn can_run_simulation(&self) -> bool {
        !self.records.is_empty()
            && self
                .validation_report
                .as_ref()
                .map(|r| !r.is_blocking)
                .unwrap_or(false)
            && !self.offer_drafts.is_empty()
            && self.dataset_error.is_none()
    }

    pub fn active_customer(&self) -> Option<&Customer> {
        let id = self.selected_customer_id?;
        self.customers.iter().find(|c| c.id == id)
    }

    pub fn active_site(&self) -> Option<&Site> {
        let id = self.selected_site_id?;
        self.sites.iter().find(|s| s.id == id)
    }

    pub fn update_prefs(&mut self, ctx: &egui::Context, f: impl FnOnce(&mut UiPreferences)) {
        f(&mut self.ui_prefs);
        apply_theme_mode(ctx, self.ui_prefs.theme_mode);
        save_ui_prefs(&self.ui_prefs);
    }

    pub fn export_selected_results_csv(&self) {
        if self.results.is_empty() {
            return;
        }
        let selected: Vec<&OfferSimulationResult> = self
            .results
            .iter()
            .enumerate()
            .filter(|(i, _)| {
                self.offer_drafts
                    .get(*i)
                    .map(|d| d.selected_for_export)
                    .unwrap_or(true)
            })
            .map(|(_, r)| r)
            .collect();
        let csv = build_client_export_csv(&selected);
        download_csv("energy_sim_client_offers.csv", &csv);
    }

    pub fn export_active_audit_csv(&self) {
        if self.results.is_empty() {
            return;
        }
        let offer_idx = self.selected_result_idx.min(self.results.len() - 1);
        let res = &self.results[offer_idx];
        let year_idx = self.audit_year_idx.min(3);
        let annual = &res.annual[year_idx];
        let csv = build_interval_trace_csv(res, year_idx);
        download_csv(&format!("audit_trace_{}_{}.csv", res.offer_id, annual.year), &csv);
    }

    pub fn select_customer(&mut self, customer_id: Uuid, ctx: &egui::Context) {
        self.selected_customer_id = Some(customer_id);
        self.editing_customer = None;
        self.show_new_site_form = false;
        self.selected_site_id = None;
        self.sites.clear();
        self.cloud_datasets.clear();
        self.selected_dataset_id = None;
        self.loaded_dataset_id = None;
        self.compare_dataset_id = None;
        self.cloud_offers.clear();
        self.simulation_runs.clear();

        if let (Some(client), Some(session)) = (&self.sync_client, &self.session) {
            self.sync_busy = Some("Loading sites...".to_string());
            run_load_sites(
                client.clone(),
                session.clone(),
                self.sync_queue.clone(),
                ctx.clone(),
                customer_id,
            );
        }
    }

    pub fn select_site(&mut self, site_id: Uuid, ctx: &egui::Context) {
        self.selected_site_id = Some(site_id);
        self.cloud_datasets.clear();
        self.selected_dataset_id = None;
        self.loaded_dataset_id = None;
        self.compare_dataset_id = None;
        self.cloud_offers.clear();
        self.simulation_runs.clear();

        if let (Some(client), Some(session)) = (&self.sync_client, &self.session) {
            self.sync_busy = Some("Loading site datasets, offers, and runs...".to_string());
            run_load_site_bundle(
                client.clone(),
                session.clone(),
                self.sync_queue.clone(),
                ctx.clone(),
                site_id,
            );
        }
    }

    pub fn load_cloud_offers_into_drafts(&mut self) {
        if self.cloud_offers.is_empty() {
            return;
        }
        self.offer_drafts = self
            .cloud_offers
            .iter()
            .map(OfferDraft::from_offer_record)
            .collect();
        self.selected_offer_idx = 0;
        self.next_offer_idx = self.offer_drafts.len() + 1;
        self.results.clear();
        self.sync_status = Some((
            false,
            format!("Loaded {} offer(s) from site into editor.", self.offer_drafts.len()),
        ));
    }

    pub fn save_offers_to_cloud(&mut self, ctx: &egui::Context) {
        let (Some(client), Some(session), Some(site_id)) =
            (&self.sync_client, &self.session, self.selected_site_id)
        else {
            self.sync_status = Some((true, "Sign in and select a Site first.".to_string()));
            return;
        };

        let items: Vec<(usize, Option<Uuid>, Option<i32>, Offer)> = self
            .offer_drafts
            .iter()
            .enumerate()
            .map(|(i, d)| (i, d.cloud_id, d.cloud_version, d.to_offer()))
            .collect();

        if items.is_empty() {
            self.sync_status = Some((true, "No offers to save.".to_string()));
            return;
        }

        self.sync_busy = Some("Saving offers to Supabase...".to_string());
        run_save_offers(
            client.clone(),
            session.clone(),
            self.sync_queue.clone(),
            ctx.clone(),
            site_id,
            items,
        );
    }

    pub fn save_results_to_cloud(&mut self, ctx: &egui::Context) {
        let (Some(client), Some(session), Some(site_id)) =
            (&self.sync_client, &self.session, self.selected_site_id)
        else {
            self.sync_status = Some((true, "Sign in and select a Site first.".to_string()));
            return;
        };
        let Some(dataset_id) = self.loaded_dataset_id else {
            self.sync_status = Some((
                true,
                "Upload or load a cloud Consumption Dataset for this site before saving runs."
                    .to_string(),
            ));
            return;
        };

        let mut pairs: Vec<(Uuid, OfferSimulationResult)> = Vec::new();
        for (idx, res) in self.results.iter().enumerate() {
            let Some(offer_id) = self.offer_drafts.get(idx).and_then(|d| d.cloud_id) else {
                self.sync_status = Some((
                    true,
                    format!(
                        "Offer '{}' is not saved to the Site yet. Click 'Save Offers to Cloud' first.",
                        res.offer_name
                    ),
                ));
                return;
            };
            pairs.push((offer_id, res.clone()));
        }

        if pairs.is_empty() {
            return;
        }

        self.sync_busy = Some("Saving simulation run snapshots...".to_string());
        run_save_simulation_runs(
            client.clone(),
            session.clone(),
            self.sync_queue.clone(),
            ctx.clone(),
            site_id,
            dataset_id,
            self.sim_params.clone(),
            pairs,
        );
    }

    pub fn poll_sync_events(&mut self, ctx: &egui::Context) {
        let events: Vec<SyncEvent> = if let Ok(mut guard) = self.sync_queue.lock() {
            guard.drain(..).collect()
        } else {
            Vec::new()
        };

        for ev in events {
            match ev {
                SyncEvent::SessionRefreshed(sess) => {
                    self.session = Some(sess);
                }
                SyncEvent::SignedIn(sess) => {
                    self.login_password.clear();
                    self.session = Some(sess.clone());
                    self.sync_status = Some((
                        false,
                        format!(
                            "Signed in as {}",
                            sess.user.email.as_deref().unwrap_or("analyst")
                        ),
                    ));
                    if let Some(client) = &self.sync_client {
                        self.sync_busy = Some("Loading customers...".to_string());
                        run_load_customers(
                            client.clone(),
                            sess,
                            self.sync_queue.clone(),
                            ctx.clone(),
                        );
                    } else {
                        self.sync_busy = None;
                    }
                }
                SyncEvent::SignedOut => {
                    self.session = None;
                    self.sync_busy = None;
                    self.customers.clear();
                    self.selected_customer_id = None;
                    self.sites.clear();
                    self.selected_site_id = None;
                    self.cloud_datasets.clear();
                    self.selected_dataset_id = None;
                    self.loaded_dataset_id = None;
                    self.compare_dataset_id = None;
                    self.cloud_offers.clear();
                    self.simulation_runs.clear();
                    self.sync_status = Some((false, "Signed out.".to_string()));
                }
                SyncEvent::CustomersLoaded(customers) => {
                    self.sync_busy = None;
                    self.customers = customers;
                    if let Some(sel) = self.selected_customer_id {
                        if !self.customers.iter().any(|c| c.id == sel) {
                            self.selected_customer_id = None;
                        }
                    }
                    if self.selected_customer_id.is_none() {
                        if let Some(first) = self.customers.first().map(|c| c.id) {
                            self.select_customer(first, ctx);
                        }
                    }
                }
                SyncEvent::CustomerCreated(customer) => {
                    self.sync_busy = None;
                    self.show_new_customer_form = false;
                    self.new_customer_name.clear();
                    self.new_customer_notes.clear();
                    let id = customer.id;
                    self.customers.insert(0, customer);
                    self.sync_status = Some((false, "Customer created.".to_string()));
                    self.select_customer(id, ctx);
                }
                SyncEvent::CustomerUpdated(customer) => {
                    self.sync_busy = None;
                    self.editing_customer = None;
                    if let Some(existing) = self.customers.iter_mut().find(|c| c.id == customer.id)
                    {
                        *existing = customer.clone();
                    }
                    self.sync_status = Some((
                        false,
                        format!("Updated customer '{}'.", customer.name),
                    ));
                }
                SyncEvent::CustomerDeleted(deleted_id) => {
                    self.sync_busy = None;
                    self.confirm_delete_customer = None;
                    self.editing_customer = None;
                    self.customers.retain(|c| c.id != deleted_id);
                    if self.selected_customer_id == Some(deleted_id) {
                        self.selected_customer_id = None;
                        self.selected_site_id = None;
                        self.sites.clear();
                        self.cloud_datasets.clear();
                        self.selected_dataset_id = None;
                        self.loaded_dataset_id = None;
                        self.compare_dataset_id = None;
                        self.cloud_offers.clear();
                        self.simulation_runs.clear();
                        if let Some(next_id) = self.customers.first().map(|c| c.id) {
                            self.select_customer(next_id, ctx);
                        }
                    }
                    self.sync_status = Some((
                        false,
                        "Customer and associated cloud data deleted.".to_string(),
                    ));
                }
                SyncEvent::SitesLoaded { customer_id, sites } => {
                    if self.selected_customer_id == Some(customer_id) {
                        self.sync_busy = None;
                        self.sites = sites;
                        if let Some(sel) = self.selected_site_id {
                            if !self.sites.iter().any(|s| s.id == sel) {
                                self.selected_site_id = None;
                            }
                        }
                        if self.selected_site_id.is_none() {
                            if let Some(first) = self.sites.first().map(|s| s.id) {
                                self.select_site(first, ctx);
                            }
                        }
                    }
                }
                SyncEvent::SiteCreated(site) => {
                    self.sync_busy = None;
                    self.show_new_site_form = false;
                    self.new_site_name.clear();
                    self.new_site_location.clear();
                    let id = site.id;
                    self.sites.push(site);
                    self.sync_status = Some((false, "Site created.".to_string()));
                    self.select_site(id, ctx);
                }
                SyncEvent::SiteBundleLoaded {
                    site_id,
                    datasets,
                    offers,
                    runs,
                } => {
                    if self.selected_site_id == Some(site_id) {
                        self.sync_busy = None;
                        self.cloud_datasets = datasets;
                        self.cloud_offers = offers;
                        self.simulation_runs = runs;
                        self.selected_dataset_id = self
                            .cloud_datasets
                            .iter()
                            .find(|d| d.status == sim_sync::DatasetStatus::Active)
                            .or_else(|| self.cloud_datasets.first())
                            .map(|d| d.id);
                    }
                }
                SyncEvent::DatasetUploaded {
                    dataset,
                    duplicate_warning,
                } => {
                    self.sync_busy = None;
                    let msg = match duplicate_warning {
                        Some(w) => format!("Uploaded v{} ({:?}). {w}", dataset.version_no, dataset.status),
                        None => format!("Uploaded dataset v{} ({:?}).", dataset.version_no, dataset.status),
                    };
                    self.upload_label.clear();
                    self.upload_change_reason.clear();
                    self.upload_supersedes_id = None;
                    self.loaded_dataset_id = Some(dataset.id);
                    self.selected_dataset_id = Some(dataset.id);
                    self.sync_status = Some((false, msg));
                    if let (Some(client), Some(sess), Some(site_id)) =
                        (&self.sync_client, &self.session, self.selected_site_id)
                    {
                        run_load_site_bundle(
                            client.clone(),
                            sess.clone(),
                            self.sync_queue.clone(),
                            ctx.clone(),
                            site_id,
                        );
                    }
                }
                SyncEvent::DatasetActivated(ds) => {
                    self.sync_busy = None;
                    self.sync_status = Some((
                        false,
                        format!("Activated v{} ('{}') as Site baseline.", ds.version_no, ds.label),
                    ));
                    if let (Some(client), Some(sess)) = (&self.sync_client, &self.session) {
                        run_load_site_bundle(
                            client.clone(),
                            sess.clone(),
                            self.sync_queue.clone(),
                            ctx.clone(),
                            ds.site_id,
                        );
                    }
                }
                SyncEvent::DatasetSuperseded(ds) => {
                    self.sync_busy = None;
                    self.sync_status = Some((
                        false,
                        format!("Marked v{} as Superseded.", ds.version_no),
                    ));
                    if let (Some(client), Some(sess)) = (&self.sync_client, &self.session) {
                        run_load_site_bundle(
                            client.clone(),
                            sess.clone(),
                            self.sync_queue.clone(),
                            ctx.clone(),
                            ds.site_id,
                        );
                    }
                }
                SyncEvent::DatasetBytesLoaded { dataset, bytes } => {
                    self.sync_busy = None;
                    self.load_uploaded_bytes(dataset.source_filename.clone(), &bytes);
                    self.mapping = dataset.column_mapping_json.clone();
                    self.assumptions = dataset.operating_assumptions_json.clone();
                    self.loaded_dataset_id = Some(dataset.id);
                    self.revalidate_and_recompute_profile();
                    self.sync_status = Some((
                        false,
                        format!(
                            "Loaded dataset v{} ('{}') into workspace.",
                            dataset.version_no, dataset.label
                        ),
                    ));
                }
                SyncEvent::OffersSaved { saved, mapped } => {
                    self.sync_busy = None;
                    for (idx, rec) in mapped {
                        if let Some(draft) = self.offer_drafts.get_mut(idx) {
                            draft.id = rec.id.to_string();
                            draft.cloud_id = Some(rec.id);
                            draft.cloud_version = Some(rec.version);
                        }
                    }
                    self.cloud_offers = saved;
                    self.sync_status = Some((
                        false,
                        format!("Saved {} offer(s) to cloud.", self.cloud_offers.len()),
                    ));
                }
                SyncEvent::RunsSaved(runs) => {
                    self.sync_busy = None;
                    let count = runs.len();
                    for r in runs {
                        self.simulation_runs.insert(0, r);
                    }
                    self.sync_status = Some((
                        false,
                        format!("Saved {count} simulation run snapshot(s) to cloud."),
                    ));
                }
                SyncEvent::Error(err) => {
                    self.sync_busy = None;
                    self.sync_status = Some((true, err));
                }
            }
        }
    }
}

pub fn build_client_export_csv(results: &[&OfferSimulationResult]) -> String {
    let mut out = String::from(
        "Offer,Metric,Unit,2022,2023,2024,2025,4-Year Sum\n",
    );
    for res in results {
        let a = &res.annual;
        let s = &res.summary;
        let name = res.offer_name.replace(',', " ");
        let rows: [(&str, &str, [f64; 5]); 8] = [
            (
                "vPPA Savings",
                "USD",
                [
                    a[0].vppa_savings_usd,
                    a[1].vppa_savings_usd,
                    a[2].vppa_savings_usd,
                    a[3].vppa_savings_usd,
                    s.vppa_savings_usd,
                ],
            ),
            (
                "RTS / Direct Wire Savings",
                "USD",
                [
                    a[0].rts_savings_usd,
                    a[1].rts_savings_usd,
                    a[2].rts_savings_usd,
                    a[3].rts_savings_usd,
                    s.rts_savings_usd,
                ],
            ),
            (
                "Total Savings",
                "USD",
                [
                    a[0].total_savings_usd,
                    a[1].total_savings_usd,
                    a[2].total_savings_usd,
                    a[3].total_savings_usd,
                    s.total_savings_usd,
                ],
            ),
            (
                "Total RECs",
                "REC (1000 kWh)",
                [
                    a[0].total_recs,
                    a[1].total_recs,
                    a[2].total_recs,
                    a[3].total_recs,
                    s.total_recs,
                ],
            ),
            (
                "Fulfillment (RE %)",
                "%",
                [
                    a[0].total_fulfillment_pct * 100.0,
                    a[1].total_fulfillment_pct * 100.0,
                    a[2].total_fulfillment_pct * 100.0,
                    a[3].total_fulfillment_pct * 100.0,
                    s.total_fulfillment_pct * 100.0,
                ],
            ),
            (
                "Cost per vPPA REC",
                "USD/REC",
                [
                    a[0].cost_per_vppa_rec_usd.unwrap_or(0.0),
                    a[1].cost_per_vppa_rec_usd.unwrap_or(0.0),
                    a[2].cost_per_vppa_rec_usd.unwrap_or(0.0),
                    a[3].cost_per_vppa_rec_usd.unwrap_or(0.0),
                    s.cost_per_vppa_rec_usd.unwrap_or(0.0),
                ],
            ),
            (
                "Cost per Total REC",
                "USD/REC",
                [
                    a[0].cost_per_total_rec_usd.unwrap_or(0.0),
                    a[1].cost_per_total_rec_usd.unwrap_or(0.0),
                    a[2].cost_per_total_rec_usd.unwrap_or(0.0),
                    a[3].cost_per_total_rec_usd.unwrap_or(0.0),
                    s.cost_per_total_rec_usd.unwrap_or(0.0),
                ],
            ),
            (
                "Change in Electricity Cost",
                "%",
                [
                    a[0].change_in_total_electricity_cost_pct.unwrap_or(0.0) * 100.0,
                    a[1].change_in_total_electricity_cost_pct.unwrap_or(0.0) * 100.0,
                    a[2].change_in_total_electricity_cost_pct.unwrap_or(0.0) * 100.0,
                    a[3].change_in_total_electricity_cost_pct.unwrap_or(0.0) * 100.0,
                    s.change_in_total_electricity_cost_pct.unwrap_or(0.0) * 100.0,
                ],
            ),
        ];
        for (metric, unit, vals) in rows {
            out.push_str(&format!(
                "{name},{metric},{unit},{:.2},{:.2},{:.2},{:.2},{:.2}\n",
                vals[0], vals[1], vals[2], vals[3], vals[4]
            ));
        }
    }
    out
}

pub fn build_interval_trace_csv(res: &OfferSimulationResult, year_idx: usize) -> String {
    let annual = &res.annual[year_idx];
    let mut out = String::from(
        "interval_idx,slot_idx,gross_kwh,dw_kwh,net_kwh,vppa_kwh,surplus_kwh,status,vwem_cents,dppa_charge_cents,strike_cents,cfd_cents,retail_cents,cost_dppa_usd,net_retail_cost_usd,vppa_savings_usd,rts_savings_usd,total_savings_usd,matched_kwh\n",
    );
    for r in &annual.intervals {
        out.push_str(&format!(
            "{},{},{:.4},{:.4},{:.4},{:.4},{:.4},{:?},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4}\n",
            r.interval_idx,
            r.slot_idx,
            r.gross_kwh,
            r.dw_kwh,
            r.net_kwh,
            r.vppa_kwh,
            r.surplus_kwh,
            r.status,
            r.vwem_cents,
            r.dppa_charge_cents,
            r.strike_cents,
            r.cfd_cents,
            r.retail_cents,
            r.cost_dppa_usd,
            r.net_retail_cost_usd,
            r.vppa_savings_usd,
            r.rts_savings_usd,
            r.total_savings_usd,
            r.matched_kwh,
        ));
    }
    out
}

pub fn trigger_file_pick(pending: Arc<Mutex<Option<(String, Vec<u8>)>>>, ctx: egui::Context) {
    #[cfg(target_arch = "wasm32")]
    {
        wasm_bindgen_futures::spawn_local(async move {
            let file = rfd::AsyncFileDialog::new()
                .add_filter("Consumption Data", &["csv", "xlsx", "xls"])
                .pick_file()
                .await;
            if let Some(f) = file {
                let name = f.file_name();
                let bytes = f.read().await;
                if let Ok(mut guard) = pending.lock() {
                    *guard = Some((name, bytes));
                }
                ctx.request_repaint();
            }
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Consumption Data", &["csv", "xlsx", "xls"])
            .pick_file()
        {
            if let Ok(bytes) = std::fs::read(&path) {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "uploaded_file".to_string());
                if let Ok(mut guard) = pending.lock() {
                    *guard = Some((name, bytes));
                }
                ctx.request_repaint();
            }
        }
    }
}

pub fn download_csv(filename: &str, content: &str) {
    #[cfg(target_arch = "wasm32")]
    {
        use wasm_bindgen::JsCast;
        if let Some(window) = web_sys::window() {
            if let Some(document) = window.document() {
                let parts = js_sys::Array::new();
                parts.push(&wasm_bindgen::JsValue::from_str(content));
                let bag = web_sys::BlobPropertyBag::new();
                bag.set_type("text/csv;charset=utf-8;");
                if let Ok(blob) = web_sys::Blob::new_with_str_sequence_and_options(&parts, &bag) {
                    if let Ok(url) = web_sys::Url::create_object_url_with_blob(&blob) {
                        if let Ok(el) = document.create_element("a") {
                            if let Ok(a) = el.dyn_into::<web_sys::HtmlAnchorElement>() {
                                a.set_href(&url);
                                a.set_download(filename);
                                a.click();
                                let _ = web_sys::Url::revoke_object_url(&url);
                            }
                        }
                    }
                }
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(path) = rfd::FileDialog::new()
            .set_file_name(filename)
            .save_file()
        {
            let _ = std::fs::write(path, content);
        }
    }
}
