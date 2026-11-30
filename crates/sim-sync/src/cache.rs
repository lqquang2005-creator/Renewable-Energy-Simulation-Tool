//! Local file cache for raw customer `.xlsx` / `.csv` files keyed by SHA-256 hash.

use crate::error::SyncError;

#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};

#[cfg(target_arch = "wasm32")]
use std::{collections::HashMap, sync::Mutex};

/// Cross-platform cache keyed by 64-char lowercase SHA-256 hex digests.
/// - Linux native: persists files under `~/.local/share/energy-sim/cache/files/`
/// - Wasm: keeps an in-memory map for the active browser session
#[derive(Debug)]
pub struct LocalFileCache {
    #[cfg(not(target_arch = "wasm32"))]
    root: PathBuf,
    #[cfg(target_arch = "wasm32")]
    mem: Mutex<HashMap<String, Vec<u8>>>,
}

impl LocalFileCache {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn new_default() -> Result<Self, SyncError> {
        let dirs =
            directories::ProjectDirs::from("com", "energy-sim", "energy-sim").ok_or_else(|| {
                SyncError::Io(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "Unable to resolve XDG data directory for cache",
                ))
            })?;
        let root = dirs.data_local_dir().join("cache").join("files");
        std::fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_root(root: impl AsRef<Path>) -> Result<Self, SyncError> {
        let root = root.as_ref().to_path_buf();
        std::fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    #[cfg(target_arch = "wasm32")]
    pub fn new_default() -> Result<Self, SyncError> {
        Ok(Self {
            mem: Mutex::new(HashMap::new()),
        })
    }

    pub fn get(&self, sha256: &str) -> Result<Option<Vec<u8>>, SyncError> {
        validate_sha256(sha256)?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = self.file_path(sha256);
            if !path.is_file() {
                return Ok(None);
            }
            Ok(Some(std::fs::read(path)?))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let guard = self
                .mem
                .lock()
                .map_err(|_| SyncError::Transport("Cache mutex poisoned".to_string()))?;
            Ok(guard.get(sha256).cloned())
        }
    }

    pub fn put(&self, sha256: &str, bytes: &[u8]) -> Result<(), SyncError> {
        validate_sha256(sha256)?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::fs::create_dir_all(&self.root)?;
            std::fs::write(self.file_path(sha256), bytes)?;
            Ok(())
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut guard = self
                .mem
                .lock()
                .map_err(|_| SyncError::Transport("Cache mutex poisoned".to_string()))?;
            guard.insert(sha256.to_string(), bytes.to_vec());
            Ok(())
        }
    }

    pub fn remove(&self, sha256: &str) -> Result<(), SyncError> {
        validate_sha256(sha256)?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            let path = self.file_path(sha256);
            if path.exists() {
                std::fs::remove_file(path)?;
            }
            Ok(())
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut guard = self
                .mem
                .lock()
                .map_err(|_| SyncError::Transport("Cache mutex poisoned".to_string()))?;
            guard.remove(sha256);
            Ok(())
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn file_path(&self, sha256: &str) -> PathBuf {
        self.root.join(format!("{sha256}.bin"))
    }
}

pub(crate) fn validate_sha256(sha256: &str) -> Result<(), SyncError> {
    if sha256.len() == 64 && sha256.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        Ok(())
    } else {
        Err(SyncError::Validation(format!(
            "Invalid SHA-256 hex digest: '{sha256}'"
        )))
    }
}
