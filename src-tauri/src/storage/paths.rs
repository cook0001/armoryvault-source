use std::fs;
use std::path::{Path, PathBuf};

pub struct AppPaths;

impl AppPaths {
    /// Returns the application data directory for ArmoryVault.
    pub fn get_app_data_dir() -> PathBuf {
        #[cfg(target_os = "macos")]
        {
            if let Some(home) = dirs::home_dir() {
                let standard = home.join("Library/Application Support/ArmoryVault");
                if standard.exists() {
                    return standard;
                }
                let tauri_default =
                    home.join("Library/Application Support/com.armoryvault.desktop");
                if tauri_default.exists() {
                    return tauri_default;
                }
                let _ = fs::create_dir_all(&standard);
                return standard;
            }
        }

        #[cfg(target_os = "windows")]
        {
            if let Some(roaming) = dirs::config_dir() {
                let dir = roaming.join("ArmoryVault");
                let _ = fs::create_dir_all(&dir);
                return dir;
            }
        }

        #[cfg(target_os = "linux")]
        {
            if let Some(data) = dirs::data_dir() {
                let dir = data.join("armoryvault");
                let _ = fs::create_dir_all(&dir);
                return dir;
            }
        }

        let fallback = PathBuf::from("./armoryvault_data");
        let _ = fs::create_dir_all(&fallback);
        fallback
    }

    pub fn get_v4_vault_path() -> PathBuf {
        Self::get_app_data_dir().join("armoryvault.v4.enc")
    }

    pub fn get_legacy_enc_path() -> PathBuf {
        Self::get_app_data_dir().join("firearms_inventory.enc")
    }

    pub fn get_photos_dir() -> PathBuf {
        let dir = Self::get_app_data_dir().join("photos");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn get_documents_dir() -> PathBuf {
        let dir = Self::get_app_data_dir().join("documents");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    /// Private temporary directory used solely when decrypting an attachment
    /// on demand for external viewing; purged on vault lock and startup.
    pub fn get_temp_view_dir() -> PathBuf {
        let dir = Self::get_app_data_dir().join(".temp_view");
        let _ = fs::create_dir_all(&dir);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700));
        }
        dir
    }

    pub fn clear_temp_view_dir() {
        let dir = Self::get_app_data_dir().join(".temp_view");
        if dir.exists() {
            let _ = fs::remove_dir_all(&dir);
        }
    }

    /// Removes any abandoned `.restore_stage_*` temporary directories left by interrupted imports.
    pub fn cleanup_stale_restore_stages() {
        let app_data = Self::get_app_data_dir();
        let Ok(entries) = fs::read_dir(&app_data) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir()
                && path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(".restore_stage_"))
            {
                let _ = fs::remove_dir_all(&path);
            }
        }
    }

    /// Validates an untrusted filename as a single safe path segment (no separators, null bytes, or traversal).
    pub fn sanitize_filename(filename: &str) -> Result<String, String> {
        let trimmed = filename.trim();
        if trimmed.is_empty()
            || trimmed == "."
            || trimmed == ".."
            || trimmed.contains('/')
            || trimmed.contains('\\')
            || trimmed.contains('\0')
        {
            return Err("Unsafe filename".to_string());
        }
        Ok(trimmed.to_string())
    }

    /// Returns true only if `candidate` resolves strictly inside `allowed_root`.
    pub fn is_path_within(candidate: &Path, allowed_root: &Path) -> bool {
        let Ok(root) = fs::canonicalize(allowed_root) else {
            return false;
        };
        let Ok(resolved) = fs::canonicalize(candidate) else {
            return false;
        };
        resolved.starts_with(&root)
    }

    /// Returns true if `candidate` is strictly contained within the vault's photos or documents directories.
    pub fn is_allowed_media_path(candidate: &Path) -> bool {
        Self::is_path_within(candidate, &Self::get_photos_dir())
            || Self::is_path_within(candidate, &Self::get_documents_dir())
    }

    /// Normalizes a raw local path or `local-file://` / `http://local-file.localhost` / `file://` URI
    /// into a filesystem `PathBuf`, stripping query strings, fragments, and percent-encoding.
    pub fn normalize_media_path(raw: &str) -> PathBuf {
        let trimmed = raw.trim();
        let no_frag = trimmed.split('#').next().unwrap_or(trimmed);
        let no_query = no_frag.split('?').next().unwrap_or(no_frag);

        let mut cleaned = no_query;
        loop {
            if let Some(rest) = cleaned.strip_prefix("http://local-file.localhost") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("https://local-file.localhost") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("local-file://localhost") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("local-file://") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("file://localhost") {
                cleaned = rest;
            } else if let Some(rest) = cleaned.strip_prefix("file://") {
                cleaned = rest;
            } else {
                break;
            }
        }

        let decoded = percent_encoding::percent_decode_str(cleaned)
            .decode_utf8_lossy()
            .to_string();

        #[cfg(target_os = "windows")]
        {
            let win_trimmed = decoded.trim_start_matches('/');
            if win_trimmed.len() >= 2 && win_trimmed.as_bytes()[1] == b':' {
                return PathBuf::from(win_trimmed);
            }
        }

        PathBuf::from(decoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sanitize_filename_rejects_traversal_and_separators() {
        assert_eq!(
            AppPaths::sanitize_filename("firearm_01.jpg").unwrap(),
            "firearm_01.jpg"
        );
        assert!(AppPaths::sanitize_filename("").is_err());
        assert!(AppPaths::sanitize_filename(".").is_err());
        assert!(AppPaths::sanitize_filename("..").is_err());
        assert!(AppPaths::sanitize_filename("../secret.txt").is_err());
        assert!(AppPaths::sanitize_filename("..\\secret.txt").is_err());
        assert!(AppPaths::sanitize_filename("sub/photo.jpg").is_err());
        assert!(AppPaths::sanitize_filename("photo\0.jpg").is_err());
    }

    #[test]
    fn test_is_path_within_enforces_canonical_confinement() {
        let base = std::env::temp_dir().join(format!("av_paths_test_{}", rand::random::<u64>()));
        let allowed = base.join("photos");
        let outside = base.join("outside.txt");
        let inside = allowed.join("safe.jpg.avenc");

        fs::create_dir_all(&allowed).unwrap();
        fs::write(&outside, b"secret").unwrap();
        fs::write(&inside, b"enc").unwrap();

        assert!(AppPaths::is_path_within(&inside, &allowed));
        assert!(!AppPaths::is_path_within(&outside, &allowed));
        assert!(!AppPaths::is_path_within(
            &allowed.join("../outside.txt"),
            &allowed
        ));

        #[cfg(unix)]
        {
            let link = allowed.join("escape_link.jpg");
            std::os::unix::fs::symlink(&outside, &link).unwrap();
            assert!(!AppPaths::is_path_within(&link, &allowed));
        }

        let _ = fs::remove_dir_all(&base);
    }
}
