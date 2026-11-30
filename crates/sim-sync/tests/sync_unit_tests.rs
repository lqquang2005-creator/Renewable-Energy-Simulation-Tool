use chrono::NaiveDateTime;
use sim_core::engine::simulate_offer;
use sim_core::models::{
    ColumnMapping, ConsumptionRecord, Offer, SimulationParams, SolarVppaConfig, StandardDatasets,
    StrikePriceMode,
};
use sim_core::parser::{parse_and_validate, read_csv_table};
use sim_sync::auth::{
    clear_session_on_disk, load_session_from_disk, save_session_to_disk, AuthSession, AuthUser,
};
use sim_sync::{
    build_storage_path, compute_sha256_hex, extract_dataset_metadata, LocalFileCache,
    NewOfferRecord, NewSimulationRun, SupabaseConfig, SyncError,
};
use uuid::Uuid;

#[test]
fn test_dotenv_parsing_and_config_validation() {
    let raw = r#"
        # Comment
        SUPABASE_URL="https://example.supabase.co/"
        SUPABASE_ANON_KEY='sb_publishable_demo_key'
    "#;
    let (url, key) = SupabaseConfig::parse_dotenv_str(raw);
    let cfg = SupabaseConfig::new(url.unwrap(), key.unwrap()).expect("valid config");
    assert_eq!(cfg.url, "https://example.supabase.co");
    assert_eq!(cfg.anon_key, "sb_publishable_demo_key");

    assert!(matches!(
        SupabaseConfig::new("not-a-url", "key"),
        Err(SyncError::Config(_))
    ));
    assert!(matches!(
        SupabaseConfig::new("https://example.supabase.co", " "),
        Err(SyncError::Config(_))
    ));
}

#[test]
fn test_sha256_and_storage_path_sanitization() {
    let digest = compute_sha256_hex(b"hello energy-sim");
    assert_eq!(digest.len(), 64);
    assert!(digest.chars().all(|c| matches!(c, '0'..='9' | 'a'..='f')));

    let owner = Uuid::nil();
    let site = Uuid::from_u128(42);
    let path = build_storage_path(owner, site, &digest, "../../Nhà máy (Số 1).xlsx");
    assert!(path.starts_with(&format!("{owner}/{site}/{digest}_")));
    assert!(!path.contains(".."));
    assert!(!path.contains(' '));
}

#[test]
fn test_local_file_cache_roundtrip_and_validation() {
    let temp_dir = std::env::temp_dir().join(format!("sim_sync_cache_test_{}", std::process::id()));
    let cache = LocalFileCache::with_root(&temp_dir).expect("cache dir");

    let payload = b"timestamp,consumption\n2025-01-01 00:00,123.4\n";
    let sha = compute_sha256_hex(payload);

    assert_eq!(cache.get(&sha).unwrap(), None);
    cache.put(&sha, payload).unwrap();
    assert_eq!(cache.get(&sha).unwrap().as_deref(), Some(payload.as_slice()));
    cache.remove(&sha).unwrap();
    assert_eq!(cache.get(&sha).unwrap(), None);

    // Path traversal or malformed sha256 must fail validation
    assert!(matches!(
        cache.get("../etc/passwd"),
        Err(SyncError::Validation(_))
    ));

    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_auth_session_expiry_and_disk_persistence() {
    let temp_dir = std::env::temp_dir().join(format!("sim_sync_auth_test_{}", std::process::id()));
    let session_path = temp_dir.join("session.json");

    let mut session = AuthSession {
        access_token: "access-123".to_string(),
        refresh_token: "refresh-456".to_string(),
        token_type: "bearer".to_string(),
        expires_in: 3600,
        expires_at: None,
        user: AuthUser {
            id: Uuid::from_u128(99),
            email: Some("analyst@example.com".to_string()),
        },
    };
    session.normalize_expiry();
    assert!(!session.is_expired(60));

    save_session_to_disk(&session_path, &session).unwrap();
    let loaded = load_session_from_disk(&session_path).unwrap().unwrap();
    assert_eq!(loaded, session);

    clear_session_on_disk(&session_path).unwrap();
    assert_eq!(load_session_from_disk(&session_path).unwrap(), None);
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_simulation_run_dto_strips_heavy_intervals() {
    let csv_str = include_str!("../../sim-core/tests/fixtures/di_consumption.csv");
    let table = read_csv_table(csv_str.as_bytes()).expect("read fixture");
    let mapping = ColumnMapping {
        timestamp_col: "excel_serial".to_string(),
        consumption_col: "consumption_kwh".to_string(),
        time_col: Some("time_slot".to_string()),
    };
    let (records, report) = parse_and_validate(&table, &mapping, "di_consumption.csv").unwrap();
    assert!(!report.is_blocking);

    let meta = extract_dataset_metadata(&records);
    assert_eq!(meta.row_count, 17_520);
    assert_eq!(meta.daily_profile_48.len(), 48);

    let datasets = StandardDatasets::load_embedded().expect("embedded datasets");
    let offer = Offer {
        id: "offer-1".to_string(),
        name: "Solar 1 MWp".to_string(),
        rts: None,
        solar_vppa: Some(SolarVppaConfig {
            size_mwp: 1.0,
            strike_price: StrikePriceMode::FixedVndPerKwh(1_100.0),
        }),
        wind_vppa: None,
    };
    let params = SimulationParams::default();
    let res = simulate_offer(&records, &offer, &params, &datasets, true).expect("simulate");
    assert_eq!(res.annual[0].intervals.len(), 17_520);

    let site_id = Uuid::from_u128(1);
    let offer_id = Uuid::from_u128(2);
    let dataset_id = Uuid::from_u128(3);

    let new_offer = NewOfferRecord::from_sim_offer(site_id, &offer);
    assert_eq!(new_offer.name, "Solar 1 MWp");

    let run_dto = NewSimulationRun::from_simulation_result(
        site_id,
        offer_id,
        dataset_id,
        "vwem_2022_2025_v1",
        &params,
        &res,
    );
    assert_eq!(run_dto.annual_results_json.len(), 4);
    let json = serde_json::to_string(&run_dto).unwrap();
    assert!(
        !json.contains("\"intervals\""),
        "annual_results_json must omit 17,520-row intervals"
    );
    assert!(json.len() < 16_384, "Snapshot JSON should stay compact");

    // Ensure extract_dataset_metadata handles synthetic single-record slices cleanly
    let single = vec![ConsumptionRecord {
        row_index: 0,
        timestamp_raw: "2025-01-01 00:00".to_string(),
        timestamp: NaiveDateTime::parse_from_str("2025-01-01 00:00", "%Y-%m-%d %H:%M").unwrap(),
        slot_idx: 0,
        is_sunday: false,
        consumption_kwh: 50.0,
    }];
    let single_meta = extract_dataset_metadata(&single);
    assert_eq!(single_meta.row_count, 1);
    assert_eq!(single_meta.data_year, Some(2025));
}
