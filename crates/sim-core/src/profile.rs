//! 48 half-hour daily load profile calculation and midday dip warning.

use serde::{Deserialize, Serialize};

use crate::models::{ConsumptionRecord, SLOTS_PER_DAY};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ProfileAggregation {
    Mean,
    Median,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum DayFilter {
    AllDays,
    WeekdayOnly,
    SundayOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MiddayDipWarning {
    pub detected: bool,
    pub shoulder_mean_kwh: f64,
    pub midday_mean_kwh: f64,
    pub drop_pct: f64,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DailyProfile {
    pub slots_kwh: Vec<f64>,
    pub midday_dip_warning: MiddayDipWarning,
}

/// Computes the 48-slot daily load profile and checks for a pronounced midday dip.
/// Never mutates source records or auto-classifies RTS.
pub fn compute_daily_profile(
    records: &[ConsumptionRecord],
    aggregation: ProfileAggregation,
    day_filter: DayFilter,
) -> DailyProfile {
    let mut buckets: Vec<Vec<f64>> = vec![Vec::new(); SLOTS_PER_DAY];

    for rec in records {
        let include = match day_filter {
            DayFilter::AllDays => true,
            DayFilter::WeekdayOnly => !rec.is_sunday,
            DayFilter::SundayOnly => rec.is_sunday,
        };
        if include && rec.slot_idx < SLOTS_PER_DAY {
            buckets[rec.slot_idx].push(rec.consumption_kwh);
        }
    }

    let mut slots_kwh = [0.0; SLOTS_PER_DAY];
    for (slot, vals) in buckets.iter_mut().enumerate() {
        if vals.is_empty() {
            continue;
        }
        slots_kwh[slot] = match aggregation {
            ProfileAggregation::Mean => vals.iter().sum::<f64>() / vals.len() as f64,
            ProfileAggregation::Median => {
                vals.sort_by(|a, b| a.total_cmp(b));
                let mid = vals.len() / 2;
                if vals.len() % 2 == 1 {
                    vals[mid]
                } else {
                    (vals[mid - 1] + vals[mid]) / 2.0
                }
            }
        };
    }

    let midday_dip_warning = detect_midday_dip(&slots_kwh, 0.15);

    DailyProfile {
        slots_kwh: slots_kwh.to_vec(),
        midday_dip_warning,
    }
}

fn detect_midday_dip(slots_kwh: &[f64; SLOTS_PER_DAY], threshold_drop_pct: f64) -> MiddayDipWarning {
    // Solar midday slots: ~09:30 to 14:30 (slots 19..29)
    // Shoulder slots: ~07:30-09:00 (slots 15..18) and ~15:00-16:30 (slots 30..33)
    let midday_slice = &slots_kwh[19..29];
    let midday_mean_kwh = midday_slice.iter().sum::<f64>() / midday_slice.len() as f64;

    let shoulder_sum: f64 =
        slots_kwh[15..18].iter().sum::<f64>() + slots_kwh[30..33].iter().sum::<f64>();
    let shoulder_mean_kwh = shoulder_sum / 6.0;

    let drop_pct = if shoulder_mean_kwh > 0.0 {
        (shoulder_mean_kwh - midday_mean_kwh) / shoulder_mean_kwh
    } else {
        0.0
    };

    let detected = drop_pct >= threshold_drop_pct;
    let message = if detected {
        Some(format!(
            "Midday consumption ({:.1} kWh) is {:.1}% lower than shoulder hours ({:.1} kWh). Existing RTS may already be reducing grid-metered load during solar hours; please confirm RTS status.",
            midday_mean_kwh,
            drop_pct * 100.0,
            shoulder_mean_kwh
        ))
    } else {
        None
    };

    MiddayDipWarning {
        detected,
        shoulder_mean_kwh,
        midday_mean_kwh,
        drop_pct,
        message,
    }
}
