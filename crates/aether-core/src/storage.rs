use crate::models::AppState;
use anyhow::Result;
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use subtle::ConstantTimeEq;

pub fn generate_secret_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

pub fn constant_time_eq_secret(provided: &str, expected: &str) -> bool {
    if provided.is_empty() || expected.is_empty() {
        return false;
    }
    let a = Sha256::digest(provided.as_bytes());
    let b = Sha256::digest(expected.as_bytes());
    a.ct_eq(&b).into()
}

pub fn write_atomic_private(path: &Path, content: &[u8]) -> Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let tmp = parent.join(format!(
        "{}.{}.tmp",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("state"),
        uuid::Uuid::new_v4().simple()
    ));

    let mut file = {
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .mode(0o600)
                .open(&tmp)?
        }
        #[cfg(not(unix))]
        {
            std::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&tmp)?
        }
    };
    file.write_all(content)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn ensure_csprng_secrets(state: &mut AppState) -> bool {
    let mut rotated = false;
    if state.settings.secret.trim().is_empty() {
        state.settings.secret = format!("ctrl_{}", generate_secret_hex(16));
        rotated = true;
    }
    if state.settings.mcp_token.trim().is_empty() {
        state.settings.mcp_token = format!("mcp_{}", generate_secret_hex(24));
        rotated = true;
    }
    if state.settings.subscription_token.trim().is_empty() {
        state.settings.subscription_token = format!("sub_{}", generate_secret_hex(24));
        rotated = true;
    }
    rotated
}

pub struct StateStore {
    path: PathBuf,
    token_path: PathBuf,
}

impl StateStore {
    pub fn new(dir: impl AsRef<Path>) -> Result<Self> {
        let dir = dir.as_ref();
        std::fs::create_dir_all(dir)?;
        Ok(Self {
            path: dir.join("state.json"),
            token_path: dir.join("daemon.token"),
        })
    }

    pub fn load_or_default(&self) -> AppState {
        if let Ok(raw) = std::fs::read_to_string(&self.path) {
            if let Ok(mut state) = serde_json::from_str::<AppState>(&raw) {
                if ensure_csprng_secrets(&mut state) {
                    let _ = self.save(&state);
                }
                return state;
            }
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let backup = self.data_dir().join(format!("state.json.corrupt.{}.bak", ts));
            let _ = write_atomic_private(&backup, raw.as_bytes());
        }
        let mut fresh = AppState::default();
        ensure_csprng_secrets(&mut fresh);
        let _ = self.save(&fresh);
        fresh
    }

    pub fn save(&self, state: &AppState) -> Result<()> {
        let payload = serde_json::to_vec_pretty(state)?;
        write_atomic_private(&self.path, &payload)
    }

    pub fn load_or_init_token(&self) -> Result<String> {
        if let Ok(existing) = std::fs::read_to_string(&self.token_path) {
            let trimmed = existing.trim();
            if trimmed.len() >= 16 {
                return Ok(trimmed.to_string());
            }
        }
        let generated = format!("aether_{}", generate_secret_hex(24));
        write_atomic_private(&self.token_path, generated.as_bytes())?;
        Ok(generated)
    }

    pub fn data_dir(&self) -> &Path {
        self.path.parent().unwrap_or_else(|| Path::new("."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csprng_boot_and_corrupt_quarantine() {
        let dir = std::env::temp_dir().join(format!("aether-v2-store-{}", uuid::Uuid::new_v4()));
        let store = StateStore::new(&dir).unwrap();
        let state = store.load_or_default();
        assert!(!state.settings.secret.is_empty());
        assert!(!state.settings.mcp_token.is_empty());
        assert!(!state.settings.subscription_token.is_empty());
        assert!(constant_time_eq_secret(&state.settings.mcp_token, &state.settings.mcp_token));
        assert!(!constant_time_eq_secret("wrong", &state.settings.mcp_token));

        std::fs::write(dir.join("state.json"), "{bad").unwrap();
        let _ = store.load_or_default();
        let has_bak = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().contains(".corrupt."));
        assert!(has_bak);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
