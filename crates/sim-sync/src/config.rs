//! Supabase client configuration loaded from environment variables or local `.env`.

use crate::error::SyncError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupabaseConfig {
    pub url: String,
    pub anon_key: String,
}

impl SupabaseConfig {
    /// Creates and validates a config from explicit URL and publishable/anon key.
    pub fn new(url: impl Into<String>, anon_key: impl Into<String>) -> Result<Self, SyncError> {
        let url = url.into().trim().trim_end_matches('/').to_string();
        let anon_key = anon_key.into().trim().to_string();

        if url.is_empty() {
            return Err(SyncError::Config("SUPABASE_URL cannot be empty".to_string()));
        }
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(SyncError::Config(
                "SUPABASE_URL must start with https:// or http://".to_string(),
            ));
        }
        if anon_key.is_empty() {
            return Err(SyncError::Config(
                "SUPABASE_ANON_KEY cannot be empty".to_string(),
            ));
        }

        Ok(Self { url, anon_key })
    }

    /// Loads `SUPABASE_URL` and `SUPABASE_ANON_KEY`:
    /// 1. Runtime process environment (`std::env::var`)
    /// 2. Local `.env` file (native only, walking up from CWD if present)
    /// 3. Compile-time `option_env!` (for Wasm / bundled builds)
    pub fn from_env() -> Result<Self, SyncError> {
        let mut url = std::env::var("SUPABASE_URL").ok().filter(|s| !s.trim().is_empty());
        let mut key = std::env::var("SUPABASE_ANON_KEY")
            .ok()
            .filter(|s| !s.trim().is_empty());

        #[cfg(not(target_arch = "wasm32"))]
        if url.is_none() || key.is_none() {
            if let Some((env_url, env_key)) = read_dotenv_upwards() {
                if url.is_none() {
                    url = env_url;
                }
                if key.is_none() {
                    key = env_key;
                }
            }
        }

        if url.is_none() {
            url = option_env!("SUPABASE_URL").map(|s| s.to_string());
        }
        if key.is_none() {
            key = option_env!("SUPABASE_ANON_KEY").map(|s| s.to_string());
        }

        let url = url.ok_or_else(|| {
            SyncError::Config("Missing SUPABASE_URL (set env var or .env)".to_string())
        })?;
        let key = key.ok_or_else(|| {
            SyncError::Config("Missing SUPABASE_ANON_KEY (set env var or .env)".to_string())
        })?;

        Self::new(url, key)
    }

    /// Parses `SUPABASE_URL` and `SUPABASE_ANON_KEY` from `.env` file content.
    pub fn parse_dotenv_str(content: &str) -> (Option<String>, Option<String>) {
        let mut url = None;
        let mut key = None;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = trimmed.split_once('=') {
                let k = k.trim();
                let v = v.trim().trim_matches('"').trim_matches('\'').to_string();
                if v.is_empty() {
                    continue;
                }
                match k {
                    "SUPABASE_URL" => url = Some(v),
                    "SUPABASE_ANON_KEY" => key = Some(v),
                    _ => {}
                }
            }
        }
        (url, key)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn read_dotenv_upwards() -> Option<(Option<String>, Option<String>)> {
    let mut dir = std::env::current_dir().ok()?;
    for _ in 0..5 {
        let candidate = dir.join(".env");
        if candidate.is_file() {
            if let Ok(text) = std::fs::read_to_string(&candidate) {
                return Some(SupabaseConfig::parse_dotenv_str(&text));
            }
        }
        if !dir.pop() {
            break;
        }
    }
    None
}
