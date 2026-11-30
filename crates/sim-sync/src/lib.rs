//! Cross-platform Supabase sync, auth, storage, and local cache crate for `energy-sim`.

pub mod auth;
pub mod cache;
pub mod client;
pub mod config;
pub mod dto;
pub mod error;

pub use auth::{AuthSession, AuthUser};
pub use cache::LocalFileCache;
pub use client::{
    build_storage_path, compute_sha256_hex, extract_dataset_metadata, DatasetMetadata,
    SupabaseClient,
};
pub use config::SupabaseConfig;
pub use dto::{
    AnnualResultSummary, ConsumptionDataset, Customer, DatasetStatus, NewConsumptionDataset,
    NewCustomer, NewOfferRecord, NewSimulationRun, NewSite, OfferPatch, OfferRecord,
    SimulationRunRecord, Site, UpdateCustomer, UpdateSite, CONSUMPTION_BUCKET,
};
pub use error::SyncError;
