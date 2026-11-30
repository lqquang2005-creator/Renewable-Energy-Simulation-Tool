//! Error types for Supabase sync, auth, storage, and local caching.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SyncError {
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Authentication required or session expired: {0}")]
    Unauthenticated(String),

    #[error("Version conflict (record was modified elsewhere): {0}")]
    Conflict(String),

    #[error("Validation / database constraint error: {0}")]
    Validation(String),

    #[error("Resource not found: {0}")]
    NotFound(String),

    #[error("HTTP {status}: {message}")]
    Http { status: u16, message: String },

    #[error("Network / transport error: {0}")]
    Transport(String),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Local I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl SyncError {
    /// Classifies PostgREST / Supabase HTTP error responses into typed variants.
    pub(crate) fn from_http(status: u16, body: &str) -> Self {
        let message = extract_supabase_message(body);
        match status {
            401 => Self::Unauthenticated(message),
            403 => Self::Unauthenticated(format!("Forbidden (RLS/permission): {message}")),
            404 => Self::NotFound(message),
            409 => Self::Conflict(message),
            400 | 422 => {
                if body.contains("23505") || body.contains("uq_consumption_datasets") {
                    Self::Conflict(message)
                } else {
                    Self::Validation(message)
                }
            }
            _ => Self::Http { status, message },
        }
    }
}

fn extract_supabase_message(body: &str) -> String {
    if let Ok(val) = serde_json::from_str::<serde_json::Value>(body) {
        for key in ["msg", "error_description", "message", "error", "hint"] {
            if let Some(s) = val.get(key).and_then(|v| v.as_str()) {
                if !s.trim().is_empty() {
                    if let Some(details) = val.get("details").and_then(|d| d.as_str()) {
                        if !details.trim().is_empty() {
                            return format!("{s} ({details})");
                        }
                    }
                    return s.to_string();
                }
            }
        }
    }
    let trimmed = body.trim();
    if trimmed.is_empty() {
        "Empty response body".to_string()
    } else {
        trimmed.to_string()
    }
}
