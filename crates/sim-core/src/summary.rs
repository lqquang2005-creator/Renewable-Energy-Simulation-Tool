//! Annual and four-year summary aggregation (sum numerators/denominators before dividing).

use crate::models::{AnnualResult, FourYearSummary};

/// Aggregates 4 annual results into a 4-year summary.
/// Never averages annual ratios; sums numerators and denominators first, then divides.
pub fn aggregate_four_year_summary(annual: &[AnnualResult; 4]) -> FourYearSummary {
    let gross_consumption_kwh: f64 = annual.iter().map(|a| a.gross_consumption_kwh).sum();
    let dw_production_kwh: f64 = annual.iter().map(|a| a.dw_production_kwh).sum();
    let net_consumption_kwh: f64 = annual.iter().map(|a| a.net_consumption_kwh).sum();
    let vppa_production_kwh: f64 = annual.iter().map(|a| a.vppa_production_kwh).sum();
    let matched_kwh: f64 = annual.iter().map(|a| a.matched_kwh).sum();
    let vppa_recs: f64 = annual.iter().map(|a| a.vppa_recs).sum();
    let dw_recs: f64 = annual.iter().map(|a| a.dw_recs).sum();
    let total_recs = vppa_recs + dw_recs;

    let gross_retail_cost_usd: f64 = annual.iter().map(|a| a.gross_retail_cost_usd).sum();
    let net_retail_cost_usd: f64 = annual.iter().map(|a| a.net_retail_cost_usd).sum();
    let dppa_cost_usd: f64 = annual.iter().map(|a| a.dppa_cost_usd).sum();
    let vppa_savings_usd: f64 = annual.iter().map(|a| a.vppa_savings_usd).sum();
    let rts_savings_usd: f64 = annual.iter().map(|a| a.rts_savings_usd).sum();
    let total_savings_usd = vppa_savings_usd + rts_savings_usd;

    let matching_pct = if vppa_production_kwh > 0.0 {
        matched_kwh / vppa_production_kwh
    } else {
        0.0
    };
    let vppa_fulfillment_pct = if gross_consumption_kwh > 0.0 {
        vppa_production_kwh / gross_consumption_kwh
    } else {
        0.0
    };
    let dw_fulfillment_pct = if gross_consumption_kwh > 0.0 {
        dw_production_kwh / gross_consumption_kwh
    } else {
        0.0
    };
    let total_fulfillment_pct = vppa_fulfillment_pct + dw_fulfillment_pct;

    let cost_per_vppa_rec_usd = if vppa_recs > 0.0 {
        Some(-vppa_savings_usd / vppa_recs)
    } else {
        None
    };
    let cost_per_total_rec_usd = if total_recs > 0.0 {
        Some(-total_savings_usd / total_recs)
    } else {
        None
    };
    let change_in_total_electricity_cost_pct = if gross_retail_cost_usd > 0.0 {
        Some(-total_savings_usd / gross_retail_cost_usd)
    } else {
        None
    };
    let change_in_vppa_electricity_cost_pct = if net_retail_cost_usd > 0.0 {
        Some(-vppa_savings_usd / net_retail_cost_usd)
    } else {
        None
    };

    FourYearSummary {
        gross_consumption_kwh,
        dw_production_kwh,
        net_consumption_kwh,
        vppa_production_kwh,
        matched_kwh,
        matching_pct,
        vppa_recs,
        dw_recs,
        total_recs,
        vppa_fulfillment_pct,
        dw_fulfillment_pct,
        total_fulfillment_pct,
        gross_retail_cost_usd,
        net_retail_cost_usd,
        dppa_cost_usd,
        vppa_savings_usd,
        rts_savings_usd,
        total_savings_usd,
        cost_per_vppa_rec_usd,
        cost_per_total_rec_usd,
        change_in_total_electricity_cost_pct,
        change_in_vppa_electricity_cost_pct,
    }
}
