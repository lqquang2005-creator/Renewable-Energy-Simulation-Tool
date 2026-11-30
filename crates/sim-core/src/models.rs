//! Domain data models with explicit units and currencies.

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

pub const INTERVALS_PER_YEAR: usize = 17_520;
pub const SLOTS_PER_DAY: usize = 48;
pub const DEFAULT_EXCHANGE_RATE_VND_PER_USD: f64 = 26_150.0;
pub const DEFAULT_DPPA_CHARGE_CENTS: f64 = 2.0;
pub const KWH_PER_REC: f64 = 1_000.0;
pub const VWEM_YEARS: [u16; 4] = [2022, 2023, 2024, 2025];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ConsumptionRecord {
    pub row_index: usize,
    pub timestamp_raw: String,
    pub timestamp: NaiveDateTime,
    /// Half-hour slot index 0..47 (0 = 00:00/00:30, 47 = 23:30/24:00).
    pub slot_idx: usize,
    pub is_sunday: bool,
    pub consumption_kwh: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ValidationSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ValidationIssue {
    pub severity: ValidationSeverity,
    pub row_index: Option<usize>,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ValidationReport {
    pub filename: String,
    pub row_count: usize,
    pub issues: Vec<ValidationIssue>,
    pub is_blocking: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DetectedColumns {
    pub headers: Vec<String>,
    pub timestamp_candidates: Vec<String>,
    pub consumption_candidates: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ColumnMapping {
    pub timestamp_col: String,
    pub consumption_col: String,
    /// Optional separate time column when date and time are split.
    pub time_col: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ShiftCount {
    One = 1,
    Two = 2,
    Three = 3,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum LunchPattern {
    NoSignificantChange,
    SignificantChange,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ExistingRtsStatus {
    Yes,
    No,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OperatingAssumptions {
    pub operating_days_per_year: u16,
    pub shift_count: ShiftCount,
    pub lunch_pattern: LunchPattern,
    pub existing_rts_status: ExistingRtsStatus,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub enum StrikePriceMode {
    FixedVndPerKwh(f64),
    FixedCentsPerKwh(f64),
    /// Fractional discount from retail price per interval (e.g. 0.27 for 27%).
    DiscountFromRetail(f64),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct RtsConfig {
    pub size_mwp: f64,
    /// RTS PPA tariff in US cents/kWh (used when tariff is known).
    pub tariff_cents_per_kwh: Option<f64>,
    /// Optional manual annual RTS savings override (USD/year) when tariff is unknown.
    pub annual_savings_override_usd: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SolarVppaConfig {
    pub size_mwp: f64,
    pub strike_price: StrikePriceMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct WindVppaConfig {
    pub size_mw: f64,
    pub strike_price: StrikePriceMode,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Offer {
    pub id: String,
    pub name: String,
    pub rts: Option<RtsConfig>,
    pub solar_vppa: Option<SolarVppaConfig>,
    pub wind_vppa: Option<WindVppaConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SimulationParams {
    pub exchange_rate_vnd_per_usd: f64,
    pub dppa_charge_cents: f64,
    pub consumption_inflator: f64,
    pub retail_price_inflator: f64,
    pub wind_location_inflator: f64,
}

impl Default for SimulationParams {
    fn default() -> Self {
        Self {
            exchange_rate_vnd_per_usd: DEFAULT_EXCHANGE_RATE_VND_PER_USD,
            dppa_charge_cents: DEFAULT_DPPA_CHARGE_CENTS,
            consumption_inflator: 1.0,
            retail_price_inflator: 1.0,
            wind_location_inflator: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StandardDatasets {
    pub vwem_2022_cents: Vec<f64>,
    pub vwem_2023_cents: Vec<f64>,
    pub vwem_2024_cents: Vec<f64>,
    pub vwem_2025_cents: Vec<f64>,
    pub dw_1mwp_kwh: Vec<f64>,
    pub solar_1mwp_kwh: Vec<f64>,
    pub windspeed_ms: Vec<f64>,
    /// Mapping from rounded integer windspeed (m/s) to 1 MW power output (kW).
    pub wind_power_curve_1mw: Vec<f64>,
    pub retail_tou_mon_sat_cents: [f64; SLOTS_PER_DAY],
    pub retail_tou_sun_cents: [f64; SLOTS_PER_DAY],
}

impl StandardDatasets {
    /// Loads the authoritative datasets embedded from `assets/`.
    pub fn load_embedded() -> Result<Self, String> {
        let vwem_csv = include_str!("../../../assets/vwem_2022_2025.csv");
        let solar_dw_csv = include_str!("../../../assets/base_solar_dw_1mwp.csv");
        let wind_speed_csv = include_str!("../../../assets/wind_speed_curve.csv");
        let wind_power_csv = include_str!("../../../assets/wind_power_curve_1mw.csv");
        let retail_tou_csv = include_str!("../../../assets/retail_tou_default.csv");

        Self::from_csv_strs(
            vwem_csv,
            solar_dw_csv,
            wind_speed_csv,
            wind_power_csv,
            retail_tou_csv,
        )
    }

    pub fn from_csv_strs(
        vwem_csv: &str,
        solar_dw_csv: &str,
        wind_speed_csv: &str,
        wind_power_csv: &str,
        retail_tou_csv: &str,
    ) -> Result<Self, String> {
        let mut vwem_2022_cents = Vec::with_capacity(INTERVALS_PER_YEAR);
        let mut vwem_2023_cents = Vec::with_capacity(INTERVALS_PER_YEAR);
        let mut vwem_2024_cents = Vec::with_capacity(INTERVALS_PER_YEAR);
        let mut vwem_2025_cents = Vec::with_capacity(INTERVALS_PER_YEAR);

        let mut rdr = csv::Reader::from_reader(vwem_csv.as_bytes());
        for rec in rdr.records() {
            let r = rec.map_err(|e| format!("vwem csv error: {e}"))?;
            vwem_2022_cents.push(parse_f64(&r[2], "vwem_2022_cents")?);
            vwem_2023_cents.push(parse_f64(&r[3], "vwem_2023_cents")?);
            vwem_2024_cents.push(parse_f64(&r[4], "vwem_2024_cents")?);
            vwem_2025_cents.push(parse_f64(&r[5], "vwem_2025_cents")?);
        }

        let mut dw_1mwp_kwh = Vec::with_capacity(INTERVALS_PER_YEAR);
        let mut solar_1mwp_kwh = Vec::with_capacity(INTERVALS_PER_YEAR);
        let mut rdr = csv::Reader::from_reader(solar_dw_csv.as_bytes());
        for rec in rdr.records() {
            let r = rec.map_err(|e| format!("solar_dw csv error: {e}"))?;
            dw_1mwp_kwh.push(parse_f64(&r[2], "dw_1mwp_kwh")?);
            solar_1mwp_kwh.push(parse_f64(&r[3], "solar_1mwp_kwh")?);
        }

        let mut windspeed_ms = Vec::with_capacity(INTERVALS_PER_YEAR);
        let mut rdr = csv::Reader::from_reader(wind_speed_csv.as_bytes());
        for rec in rdr.records() {
            let r = rec.map_err(|e| format!("wind_speed csv error: {e}"))?;
            windspeed_ms.push(parse_f64(&r[2], "windspeed_ms")?);
        }

        let mut wind_power_curve_1mw = Vec::new();
        let mut rdr = csv::Reader::from_reader(wind_power_csv.as_bytes());
        for rec in rdr.records() {
            let r = rec.map_err(|e| format!("wind_power csv error: {e}"))?;
            let ws: usize = r[0]
                .trim()
                .parse()
                .map_err(|e| format!("windspeed_ms int parse error: {e}"))?;
            let p = parse_f64(&r[1], "power_kw_per_1mw")?;
            if wind_power_curve_1mw.len() <= ws {
                wind_power_curve_1mw.resize(ws + 1, 0.0);
            }
            wind_power_curve_1mw[ws] = p;
        }

        let mut retail_tou_mon_sat_cents = [0.0; SLOTS_PER_DAY];
        let mut retail_tou_sun_cents = [0.0; SLOTS_PER_DAY];
        let mut rdr = csv::Reader::from_reader(retail_tou_csv.as_bytes());
        for rec in rdr.records() {
            let r = rec.map_err(|e| format!("retail_tou csv error: {e}"))?;
            let slot: usize = r[0]
                .trim()
                .parse()
                .map_err(|e| format!("slot_idx parse error: {e}"))?;
            if slot < SLOTS_PER_DAY {
                retail_tou_mon_sat_cents[slot] = parse_f64(&r[2], "mon_sat_cents")?;
                retail_tou_sun_cents[slot] = parse_f64(&r[3], "sun_cents")?;
            }
        }

        if vwem_2022_cents.len() != INTERVALS_PER_YEAR
            || dw_1mwp_kwh.len() != INTERVALS_PER_YEAR
            || solar_1mwp_kwh.len() != INTERVALS_PER_YEAR
            || windspeed_ms.len() != INTERVALS_PER_YEAR
        {
            return Err("Standard datasets must contain exactly 17,520 intervals".to_string());
        }

        Ok(Self {
            vwem_2022_cents,
            vwem_2023_cents,
            vwem_2024_cents,
            vwem_2025_cents,
            dw_1mwp_kwh,
            solar_1mwp_kwh,
            windspeed_ms,
            wind_power_curve_1mw,
            retail_tou_mon_sat_cents,
            retail_tou_sun_cents,
        })
    }

    pub fn vwem_for_year(&self, year: u16) -> Option<&[f64]> {
        match year {
            2022 => Some(&self.vwem_2022_cents),
            2023 => Some(&self.vwem_2023_cents),
            2024 => Some(&self.vwem_2024_cents),
            2025 => Some(&self.vwem_2025_cents),
            _ => None,
        }
    }

    pub fn wind_power_1mw_kw(&self, windspeed_ms: f64) -> f64 {
        if windspeed_ms < 0.0 {
            return 0.0;
        }
        let rounded = windspeed_ms.round() as usize;
        if rounded >= self.wind_power_curve_1mw.len() {
            0.0
        } else {
            self.wind_power_curve_1mw[rounded]
        }
    }
}

fn parse_f64(s: &str, field: &str) -> Result<f64, String> {
    s.trim()
        .parse::<f64>()
        .map_err(|e| format!("Failed to parse {field} '{s}': {e}"))
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum IntervalStatus {
    Surplus,
    Deficit,
    Adequate,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct IntervalRecord {
    pub interval_idx: usize,
    pub slot_idx: usize,
    pub gross_kwh: f64,
    pub dw_kwh: f64,
    pub net_kwh: f64,
    pub vppa_kwh: f64,
    pub surplus_kwh: f64,
    pub status: IntervalStatus,
    pub vwem_cents: f64,
    pub dppa_charge_cents: f64,
    pub strike_cents: f64,
    pub cfd_cents: f64,
    pub retail_cents: f64,
    pub cost_dppa_usd: f64,
    pub net_retail_cost_usd: f64,
    pub gross_retail_cost_usd: f64,
    pub vppa_savings_usd: f64,
    pub rts_savings_usd: f64,
    pub total_savings_usd: f64,
    pub matched_kwh: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AnnualResult {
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
    pub intervals: Vec<IntervalRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FourYearSummary {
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

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct OfferSimulationResult {
    pub offer_id: String,
    pub offer_name: String,
    pub annual: [AnnualResult; 4],
    pub summary: FourYearSummary,
    pub warnings: Vec<String>,
}
