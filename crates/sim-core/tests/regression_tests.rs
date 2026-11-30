use sim_core::engine::simulate_offer;
use sim_core::models::{
    ColumnMapping, Offer, RtsConfig, SimulationParams, SolarVppaConfig, StandardDatasets,
    StrikePriceMode, WindVppaConfig, INTERVALS_PER_YEAR,
};
use sim_core::parser::{detect_columns, parse_and_validate, read_csv_table};
use sim_core::profile::{compute_daily_profile, DayFilter, ProfileAggregation};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_embedded_datasets_load() {
    let ds = StandardDatasets::load_embedded().expect("embedded datasets should load");
    assert_eq!(ds.vwem_2022_cents.len(), INTERVALS_PER_YEAR);
    assert_eq!(ds.vwem_2023_cents.len(), INTERVALS_PER_YEAR);
    assert_eq!(ds.vwem_2024_cents.len(), INTERVALS_PER_YEAR);
    assert_eq!(ds.vwem_2025_cents.len(), INTERVALS_PER_YEAR);
    assert_eq!(ds.dw_1mwp_kwh.len(), INTERVALS_PER_YEAR);
    assert_eq!(ds.solar_1mwp_kwh.len(), INTERVALS_PER_YEAR);
    assert_eq!(ds.windspeed_ms.len(), INTERVALS_PER_YEAR);
    assert_eq!(ds.wind_power_curve_1mw.len(), 26);
}

#[test]
fn test_parser_validation_non_destructive_and_blocking() {
    let csv_data = "\
timestamp,consumption
2024-01-01 00:00,100.5
2024-01-01 00:30,-12.0
2024-01-01 00:30,50.0
2024-01-01 01:30,bad_num
";
    let table = read_csv_table(csv_data.as_bytes()).unwrap();
    let detected = detect_columns(&table);
    assert_eq!(detected.timestamp_candidates, vec!["timestamp"]);
    assert_eq!(detected.consumption_candidates, vec!["consumption"]);

    let mapping = ColumnMapping {
        timestamp_col: "timestamp".to_string(),
        consumption_col: "consumption".to_string(),
        time_col: None,
    };
    let (records, report) = parse_and_validate(&table, &mapping, "test.csv").unwrap();
    assert!(report.is_blocking);
    // Negative value preserved, invalid row skipped from parsed records
    assert_eq!(records[1].consumption_kwh, -12.0);
    assert!(report.issues.iter().any(|i| i.code == "DUPLICATE_TIMESTAMP"));
    assert!(report.issues.iter().any(|i| i.code == "NON_NUMERIC_CONSUMPTION"));
    assert!(report.issues.iter().any(|i| i.code == "NEGATIVE_CONSUMPTION"));
}

#[test]
fn test_daily_profile_midday_dip_warning() {
    let mut csv = String::from("excel_serial,time_slot,consumption_kwh\n");
    // Build 1 day (48 slots) with a pronounced midday dip
    for slot in 0..48 {
        let hour = (slot + 1) / 2;
        let min = if slot % 2 == 0 { 30 } else { 0 };
        let time_str = if slot == 47 {
            "24:00".to_string()
        } else {
            format!("{hour:02}:{min:02}")
        };
        let val = if (19..29).contains(&slot) { 40.0 } else { 100.0 };
        csv.push_str(&format!("45292,{time_str},{val}\n"));
    }
    let table = read_csv_table(csv.as_bytes()).unwrap();
    let mapping = ColumnMapping {
        timestamp_col: "excel_serial".to_string(),
        consumption_col: "consumption_kwh".to_string(),
        time_col: Some("time_slot".to_string()),
    };
    let (records, _) = parse_and_validate(&table, &mapping, "dip.csv").unwrap();
    let profile = compute_daily_profile(&records, ProfileAggregation::Mean, DayFilter::AllDays);
    assert!(profile.midday_dip_warning.detected);
    assert!(approx_eq(profile.midday_dip_warning.drop_pct, 0.60, 1e-6));
}

#[test]
fn regression_di_solar_vppa_2022_2025() {
    let ds = StandardDatasets::load_embedded().unwrap();
    let csv_str = include_str!("fixtures/di_consumption.csv");
    let table = read_csv_table(csv_str.as_bytes()).unwrap();
    let mapping = ColumnMapping {
        timestamp_col: "excel_serial".to_string(),
        consumption_col: "consumption_kwh".to_string(),
        time_col: Some("time_slot".to_string()),
    };
    let (records, report) = parse_and_validate(&table, &mapping, "di_consumption.csv").unwrap();
    assert!(!report.is_blocking);
    assert_eq!(records.len(), INTERVALS_PER_YEAR);

    let offer = Offer {
        id: "di-solar".to_string(),
        name: "DI 1MWp Solar vPPA + 0.6MWp DW".to_string(),
        rts: Some(RtsConfig {
            size_mwp: 0.6,
            tariff_cents_per_kwh: None,
            annual_savings_override_usd: Some(10_896.0),
        }),
        solar_vppa: Some(SolarVppaConfig {
            size_mwp: 1.0,
            strike_price: StrikePriceMode::FixedVndPerKwh(1100.0),
        }),
        wind_vppa: None,
    };

    let params = SimulationParams {
        exchange_rate_vnd_per_usd: 26_150.0,
        dppa_charge_cents: 2.0,
        consumption_inflator: 1.3,
        retail_price_inflator: 1.05,
        wind_location_inflator: 1.0,
    };

    let res = simulate_offer(&records, &offer, &params, &ds, false).unwrap();

    // Verify 2022-2025 vPPA savings match DI workbook Sensitivity sheet within $0.01
    let expected_vppa_savings = [
        19_394.727426083191,
        19_455.626197514888,
        18_136.842651412713,
        8_641.4946266439983,
    ];
    for (i, exp) in expected_vppa_savings.iter().enumerate() {
        let actual = res.annual[i].vppa_savings_usd;
        assert!(
            approx_eq(actual, *exp, 1e-2),
            "Year {} vppa_savings_usd mismatch: actual={actual}, expected={exp}",
            2022 + i
        );
    }

    assert!(approx_eq(res.annual[0].vppa_production_kwh, 1_473_216.1483333351, 1e-3));
    assert!(approx_eq(res.annual[0].dw_production_kwh, 883_929.68900000432, 1e-3));
    assert!(approx_eq(res.annual[0].net_retail_cost_usd, 227_564.27630830475, 1e-2));
    assert!(approx_eq(
        res.annual[0].cost_per_vppa_rec_usd.unwrap(),
        -13.164889244544767,
        1e-4
    ));
    assert!(approx_eq(
        res.annual[0].cost_per_total_rec_usd.unwrap(),
        -12.85059538800169,
        1e-4
    ));

    // 4-year summary: sum numerators/denominators (NOT average of annual ratios!)
    assert!(approx_eq(res.summary.vppa_savings_usd, 65_628.690901654787, 1e-2));
    assert!(approx_eq(res.summary.total_savings_usd, 109_212.69090165479, 1e-2));
    let expected_4yr_cost_per_total_rec = -res.summary.total_savings_usd / res.summary.total_recs;
    assert!(approx_eq(
        res.summary.cost_per_total_rec_usd.unwrap(),
        expected_4yr_cost_per_total_rec,
        1e-9
    ));
}

#[test]
fn regression_terumo_wind_vppa_2022_2025() {
    let ds = StandardDatasets::load_embedded().unwrap();
    let csv_str = include_str!("fixtures/terumo_consumption.csv");
    let table = read_csv_table(csv_str.as_bytes()).unwrap();
    let mapping = ColumnMapping {
        timestamp_col: "excel_serial".to_string(),
        consumption_col: "consumption_kwh".to_string(),
        time_col: Some("time_slot".to_string()),
    };
    let (records, report) = parse_and_validate(&table, &mapping, "terumo_consumption.csv").unwrap();
    assert!(!report.is_blocking);
    assert_eq!(records.len(), INTERVALS_PER_YEAR);

    let offer = Offer {
        id: "terumo-wind".to_string(),
        name: "Terumo 2.6MW Wind vPPA + 1.74x DW".to_string(),
        rts: Some(RtsConfig {
            size_mwp: 1.74,
            tariff_cents_per_kwh: None,
            annual_savings_override_usd: Some(62_637.0),
        }),
        solar_vppa: None,
        wind_vppa: Some(WindVppaConfig {
            size_mw: 2.6,
            strike_price: StrikePriceMode::DiscountFromRetail(0.27),
        }),
    };

    let params = SimulationParams {
        exchange_rate_vnd_per_usd: 26_150.0,
        dppa_charge_cents: 2.0,
        consumption_inflator: 1.0,
        retail_price_inflator: 1.05,
        wind_location_inflator: 1.0,
    };

    let res = simulate_offer(&records, &offer, &params, &ds, false).unwrap();

    // 2022 exact match
    assert!(
        approx_eq(res.annual[0].vppa_savings_usd, 15_632.443803532662, 1e-2),
        "2022 vppa_savings_usd={}",
        res.annual[0].vppa_savings_usd
    );
    // 2022-2025 rounded values from sensitivity sheet
    let expected_rounded = [15_632.0, 17_725.0, 16_966.0, 4_001.0];
    for (i, exp) in expected_rounded.iter().enumerate() {
        let actual = res.annual[i].vppa_savings_usd;
        assert!(
            approx_eq(actual, *exp, 1.0),
            "Year {} vppa_savings_usd mismatch: actual={actual}, expected~={exp}",
            2022 + i
        );
    }

    assert!(approx_eq(res.annual[0].vppa_production_kwh, 8_175_306.5333339414, 1e-2));
    assert!(approx_eq(res.annual[0].dw_production_kwh, 2_563_396.0980999982, 1e-2));
    assert!(approx_eq(
        res.annual[0].cost_per_vppa_rec_usd.unwrap(),
        -1.9121538427694471,
        1e-4
    ));
    assert!(approx_eq(
        res.annual[0].cost_per_total_rec_usd.unwrap(),
        -7.2885381493314849,
        1e-4
    ));
}
