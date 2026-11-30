//! Supabase Auth session types, expiry tracking, and optional Linux session persistence.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[cfg(not(target_arch = "wasm32"))]
use crate::error::SyncError;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthUser {
    pub id: Uuid,
    pub email: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthSession {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: i64,
    #[serde(default)]
    pub expires_at: Option<i64>,
    pub user: AuthUser,
}

impl AuthSession {
    /// Populates `expires_at` if Supabase omitted it in the token payload.
    pub fn normalize_expiry(&mut self) {
        if self.expires_at.is_none() && self.expires_in > 0 {
            self.expires_at = Some(current_unix_secs() + self.expires_in);
        }
    }

    /// Returns true if the access token is expired or within `leeway_secs` of expiring.
    pub fn is_expired(&self, leeway_secs: i64) -> bool {
        match self.expires_at {
            Some(exp) => current_unix_secs() + leeway_secs >= exp,
            None => false,
        }
    }
}

pub(crate) fn current_unix_secs() -> i64 {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() / 1000.0) as i64
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn default_session_path() -> Result<std::path::PathBuf, SyncError> {
    let dirs = directories::ProjectDirs::from("com", "energy-sim", "energy-sim").ok_or_else(|| {
        SyncError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Unable to resolve XDG data directory",
        ))
    })?;
    Ok(dirs.data_local_dir().join("session.json"))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn save_session_to_disk(
    path: &std::path::Path,
    session: &AuthSession,
) -> Result<(), SyncError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(session)?;
    std::fs::write(path, json)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        std::fs::set_permissions(path, perms)?;
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub fn load_session_from_disk(path: &std::path::Path) -> Result<Option<AuthSession>, SyncError> {
    if !path.is_file() {
        return Ok(None);
    }
    let raw = std::fs::read_to_string(path)?;
    let mut session: AuthSession = serde_json::from_str(&raw)?;
    session.normalize_expiry();
    Ok(Some(session))
}

#[cfg(not(target_arch = "wasm32"))]
pub fn clear_session_on_disk(path: &std::path::Path) -> Result<(), SyncError> {
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
