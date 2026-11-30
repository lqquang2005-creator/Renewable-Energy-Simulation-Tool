//! Multi-year (2022-2025) VWEM simulation engine for RTS, Solar vPPA, and Wind vPPA.

use thiserror::Error;

use crate::models::{
    AnnualResult, ConsumptionRecord, IntervalRecord, IntervalStatus, Offer,
    OfferSimulationResult, SimulationParams, StandardDatasets, StrikePriceMode, INTERVALS_PER_YEAR,
    KWH_PER_REC, VWEM_YEARS,
};
use crate::summary::aggregate_four_year_summary;

#[derive(Debug, Error)]
pub enum SimError {
    #[error("Expected at least {expected} intervals, got {actual}")]
    InsufficientIntervals { expected: usize, actual: usize },
    #[error("Invalid simulation parameter: {0}")]
    InvalidParameter(String),
}

/// Runs a single offer across all four VWEM years (2022-2025) in one execution.
pub fn simulate_offer(
    records: &[ConsumptionRecord],
    offer: &Offer,
    params: &SimulationParams,
    datasets: &StandardDatasets,
    include_intervals: bool,
) -> Result<OfferSimulationResult, SimError> {
    if records.len() < INTERVALS_PER_YEAR {
        return Err(SimError::InsufficientIntervals {
            expected: INTERVALS_PER_YEAR,
            actual: records.len(),
        });
    }
    if params.exchange_rate_vnd_per_usd <= 0.0 {
        return Err(SimError::InvalidParameter(
            "exchange_rate_vnd_per_usd must be positive".to_string(),
        ));
    }

    let mut warnings = Vec::new();
    if records.len() > INTERVALS_PER_YEAR {
        warnings.push(format!(
            "Customer file has {} intervals; using first {} intervals to align with VWEM series.",
            records.len(),
            INTERVALS_PER_YEAR
        ));
    }

    let mut annual_results = Vec::with_capacity(4);
    for year in VWEM_YEARS {
        let vwem = datasets
            .vwem_for_year(year)
            .expect("VWEM_YEARS must exist in StandardDatasets");
        let res = simulate_year(
            year,
            &records[..INTERVALS_PER_YEAR],
            vwem,
            offer,
            params,
            datasets,
            include_intervals,
        );
        annual_results.push(res);
    }

    let annual: [AnnualResult; 4] = annual_results
        .try_into()
        .expect("Exactly 4 VWEM years");
    let summary = aggregate_four_year_summary(&annual);

    Ok(OfferSimulationResult {
        offer_id: offer.id.clone(),
        offer_name: offer.name.clone(),
        annual,
        summary,
        warnings,
    })
}

fn resolve_strike_cents(
    mode: StrikePriceMode,
    retail_cents: f64,
    exchange_rate_vnd_per_usd: f64,
) -> f64 {
    match mode {
        StrikePriceMode::FixedVndPerKwh(vnd) => vnd / exchange_rate_vnd_per_usd * 100.0,
        StrikePriceMode::FixedCentsPerKwh(cents) => cents,
        StrikePriceMode::DiscountFromRetail(discount) => retail_cents * (1.0 - discount),
    }
}

fn simulate_year(
    year: u16,
    records: &[ConsumptionRecord],
    vwem_cents_series: &[f64],
    offer: &Offer,
    params: &SimulationParams,
    datasets: &StandardDatasets,
    include_intervals: bool,
) -> AnnualResult {
    let mut gross_consumption_kwh = 0.0;
    let mut dw_production_kwh = 0.0;
    let mut net_consumption_kwh = 0.0;
    let mut vppa_production_kwh = 0.0;
    let mut matched_kwh_sum = 0.0;

    let mut gross_retail_cost_usd = 0.0;
    let mut net_retail_cost_usd = 0.0;
    let mut dppa_cost_usd = 0.0;
    let mut vppa_savings_usd = 0.0;
    let mut rts_savings_usd = 0.0;

    let mut intervals = if include_intervals {
        Vec::with_capacity(INTERVALS_PER_YEAR)
    } else {
        Vec::new()
    };

    let rts_override_per_interval = offer
        .rts
        .as_ref()
        .and_then(|r| r.annual_savings_override_usd)
        .map(|annual| annual / INTERVALS_PER_YEAR as f64);

    for (i, rec) in records.iter().enumerate() {
        let slot = rec.slot_idx;
        let gross_kwh = rec.consumption_kwh * params.consumption_inflator;

        let dw_kwh = match &offer.rts {
            Some(rts) => datasets.dw_1mwp_kwh[i] * rts.size_mwp,
            None => 0.0,
        };
        let net_kwh = (gross_kwh - dw_kwh).max(0.0);

        let retail_base_cents = if rec.is_sunday {
            datasets.retail_tou_sun_cents[slot]
        } else {
            datasets.retail_tou_mon_sat_cents[slot]
        };
        let retail_cents = retail_base_cents * params.retail_price_inflator;
        let vwem_cents = vwem_cents_series[i];
        let dppa_charge_cents = params.dppa_charge_cents;

        let solar_kwh = match &offer.solar_vppa {
            Some(s) => datasets.solar_1mwp_kwh[i] * s.size_mwp,
            None => 0.0,
        };
        let wind_kwh = match &offer.wind_vppa {
            Some(w) => {
                let ws = datasets.windspeed_ms[i] * params.wind_location_inflator;
                datasets.wind_power_1mw_kw(ws) * w.size_mw / 2.0
            }
            None => 0.0,
        };
        let vppa_kwh = solar_kwh + wind_kwh;

        let solar_strike_cents = offer
            .solar_vppa
            .as_ref()
            .map(|s| resolve_strike_cents(s.strike_price, retail_cents, params.exchange_rate_vnd_per_usd))
            .unwrap_or(0.0);
        let wind_strike_cents = offer
            .wind_vppa
            .as_ref()
            .map(|w| resolve_strike_cents(w.strike_price, retail_cents, params.exchange_rate_vnd_per_usd))
            .unwrap_or(0.0);

        let weighted_strike_cents = if vppa_kwh > 0.0 {
            (solar_kwh * solar_strike_cents + wind_kwh * wind_strike_cents) / vppa_kwh
        } else {
            0.0
        };
        let cfd_cents = if vppa_kwh > 0.0 {
            weighted_strike_cents - vwem_cents
        } else {
            0.0
        };

        let surplus_kwh = vppa_kwh - net_kwh;
        let status = if vppa_kwh > net_kwh {
            IntervalStatus::Surplus
        } else if vppa_kwh < net_kwh {
            IntervalStatus::Deficit
        } else {
            IntervalStatus::Adequate
        };

        let cost_dppa_usd = match status {
            IntervalStatus::Surplus => {
                (net_kwh * vwem_cents
                    + net_kwh * dppa_charge_cents
                    + vppa_kwh * cfd_cents)
                    / 100.0
            }
            IntervalStatus::Deficit | IntervalStatus::Adequate => {
                (vppa_kwh * vwem_cents
                    + vppa_kwh * dppa_charge_cents
                    + vppa_kwh * cfd_cents
                    + (net_kwh - vppa_kwh) * retail_cents)
                    / 100.0
            }
        };

        let net_retail_usd = net_kwh * retail_cents / 100.0;
        let gross_retail_usd = gross_kwh * retail_cents / 100.0;
        let interval_vppa_savings_usd = if vppa_kwh > 0.0 {
            net_retail_usd - cost_dppa_usd
        } else {
            0.0
        };

        let interval_rts_savings_usd = if let Some(override_usd) = rts_override_per_interval {
            override_usd
        } else if let Some(rts) = &offer.rts {
            if let Some(tariff_cents) = rts.tariff_cents_per_kwh {
                dw_kwh * (retail_cents - tariff_cents) / 100.0
            } else {
                0.0
            }
        } else {
            0.0
        };

        let interval_total_savings_usd = interval_vppa_savings_usd + interval_rts_savings_usd;
        let matched_kwh = net_kwh.min(vppa_kwh);

        gross_consumption_kwh += gross_kwh;
        dw_production_kwh += dw_kwh;
        net_consumption_kwh += net_kwh;
        vppa_production_kwh += vppa_kwh;
        matched_kwh_sum += matched_kwh;

        gross_retail_cost_usd += gross_retail_usd;
        net_retail_cost_usd += net_retail_usd;
        dppa_cost_usd += cost_dppa_usd;
        vppa_savings_usd += interval_vppa_savings_usd;
        rts_savings_usd += interval_rts_savings_usd;

        if include_intervals {
            intervals.push(IntervalRecord {
                interval_idx: i,
                slot_idx: slot,
                gross_kwh,
                dw_kwh,
                net_kwh,
                vppa_kwh,
                surplus_kwh,
                status,
                vwem_cents,
                dppa_charge_cents,
                strike_cents: weighted_strike_cents,
                cfd_cents,
                retail_cents,
                cost_dppa_usd,
                net_retail_cost_usd: net_retail_usd,
                gross_retail_cost_usd: gross_retail_usd,
                vppa_savings_usd: interval_vppa_savings_usd,
                rts_savings_usd: interval_rts_savings_usd,
                total_savings_usd: interval_total_savings_usd,
                matched_kwh,
            });
        }
    }

    let total_savings_usd = vppa_savings_usd + rts_savings_usd;
    let vppa_recs = vppa_production_kwh / KWH_PER_REC;
    let dw_recs = dw_production_kwh / KWH_PER_REC;
    let total_recs = vppa_recs + dw_recs;

    let matching_pct = if vppa_production_kwh > 0.0 {
        matched_kwh_sum / vppa_production_kwh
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

    AnnualResult {
        year,
        gross_consumption_kwh,
        dw_production_kwh,
        net_consumption_kwh,
        vppa_production_kwh,
        matched_kwh: matched_kwh_sum,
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
        intervals,
    }
}
