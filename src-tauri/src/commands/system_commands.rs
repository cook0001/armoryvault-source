use crate::commands::vault_commands::AppState;
use crate::crypto::VaultCrypto;
use crate::storage::{AppPaths, Database, MediaManager};
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use zip::write::SimpleFileOptions;
use zip::CompressionMethod;

#[tauri::command]
pub fn save_base64_photo(
    base64_data: String,
    filename: String,
    state: State<AppState>,
) -> Result<String, String> {
    let vault = state.vault.lock().map_err(|e| e.to_string())?;
    MediaManager::save_base64_photo(&vault, &base64_data, &filename)
}

#[tauri::command]
pub fn save_base64_document(
    base64_data: String,
    filename: String,
    state: State<AppState>,
) -> Result<String, String> {
    let vault = state.vault.lock().map_err(|e| e.to_string())?;
    MediaManager::save_base64_document(&vault, &base64_data, &filename)
}

#[tauri::command]
pub fn get_backup_folder() -> Option<String> {
    let config_path = AppPaths::get_app_data_dir().join("config.json");
    if let Ok(content) = std::fs::read_to_string(config_path) {
        if let Ok(val) = serde_json::from_str::<Value>(&content) {
            return val
                .get("backup_folder")
                .or_else(|| val.get("backupPath"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
        }
    }
    None
}

#[tauri::command]
pub fn select_backup_folder() -> Option<String> {
    let picked = rfd::FileDialog::new()
        .set_title("Select Backup Folder")
        .pick_folder();

    if let Some(path) = picked {
        let folder_str = path.to_string_lossy().to_string();
        let config_path = AppPaths::get_app_data_dir().join("config.json");
        let mut cfg = if let Ok(c) = std::fs::read_to_string(&config_path) {
            serde_json::from_str::<Value>(&c).unwrap_or(json!({}))
        } else {
            json!({})
        };
        cfg["backup_folder"] = json!(folder_str.clone());
        let _ = std::fs::write(
            config_path,
            serde_json::to_string_pretty(&cfg).unwrap_or_default(),
        );
        let _ = perform_auto_backup();
        Some(folder_str)
    } else {
        None
    }
}

/// Copies the active v4 encrypted vault to the configured backup directory with date-stamping
/// and retains only the 5 most recent backups.
pub fn perform_auto_backup() -> Result<(), String> {
    let backup_dir = match get_backup_folder() {
        Some(d) if !d.trim().is_empty() => PathBuf::from(d),
        _ => return Ok(()),
    };

    if !backup_dir.exists() || !backup_dir.is_dir() {
        return Ok(());
    }

    let vault_enc = AppPaths::get_v4_vault_path();
    if vault_enc.exists() {
        let date_str = chrono::Utc::now().format("%Y-%m-%d").to_string();
        let dest = backup_dir.join(format!("ArmoryVault_Backup_{}.v4.enc", date_str));
        let _ = std::fs::copy(&vault_enc, dest);
    }

    rotate_backups(&backup_dir, 5);
    Ok(())
}

fn rotate_backups(backup_dir: &Path, max_backups: usize) {
    let Ok(entries) = std::fs::read_dir(backup_dir) else {
        return;
    };
    let mut backup_files: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("ArmoryVault_Backup_") && n.ends_with(".v4.enc"))
        })
        .collect();

    backup_files.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
    for old_file in backup_files.iter().skip(max_backups) {
        let _ = std::fs::remove_file(old_file);
    }
}

fn add_dir_to_zip<W: Write + std::io::Seek>(
    zip: &mut zip::ZipWriter<W>,
    base_dir: &Path,
    current_dir: &Path,
    options: SimpleFileOptions,
) -> Result<(), String> {
    if !current_dir.exists() {
        return Ok(());
    }
    for entry in std::fs::read_dir(current_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let rel_path = match path.strip_prefix(base_dir) {
            Ok(p) => p,
            Err(_) => continue,
        };
        let rel_str = rel_path.to_string_lossy().replace('\\', "/");

        if path.is_dir() {
            let _ = zip.add_directory(&rel_str, options);
            add_dir_to_zip(zip, base_dir, &path, options)?;
        } else if path.is_file() {
            zip.start_file(&rel_str, options).map_err(|e| e.to_string())?;
            let data = std::fs::read(&path).map_err(|e| e.to_string())?;
            zip.write_all(&data).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub fn create_zip_backup_from_dir(app_data: &Path, zip_path: &Path) -> Result<Value, String> {
    let file = std::fs::File::create(zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for filename in ["armoryvault.v4.enc", "config.json"] {
        let f_path = app_data.join(filename);
        if f_path.exists() && f_path.is_file() {
            zip.start_file(filename, options).map_err(|e| e.to_string())?;
            let data = std::fs::read(&f_path).map_err(|e| e.to_string())?;
            zip.write_all(&data).map_err(|e| e.to_string())?;
        }
    }

    let photos_dir = app_data.join("photos");
    if photos_dir.exists() {
        add_dir_to_zip(&mut zip, app_data, &photos_dir, options)?;
    }

    let docs_dir = app_data.join("documents");
    if docs_dir.exists() {
        add_dir_to_zip(&mut zip, app_data, &docs_dir, options)?;
    }

    zip.finish().map_err(|e| e.to_string())?;

    Ok(json!({
        "success": true,
        "filePath": zip_path.to_string_lossy().to_string()
    }))
}

#[tauri::command]
pub fn create_zip_backup() -> Result<Value, String> {
    let default_date = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let default_filename = format!("ArmoryVault_Full_Backup_{}.zip", default_date);

    let picked = rfd::FileDialog::new()
        .set_title("Save Full Encrypted Backup Archive (.zip)")
        .set_file_name(&default_filename)
        .add_filter("Zip Archives (*.zip)", &["zip"])
        .save_file();

    let zip_path = match picked {
        Some(p) => p,
        None => return Ok(json!({ "success": false, "canceled": true })),
    };

    create_zip_backup_from_dir(&AppPaths::get_app_data_dir(), &zip_path)
}

struct RestoreStageGuard(Option<PathBuf>);

impl RestoreStageGuard {
    fn new(path: PathBuf) -> Self {
        Self(Some(path))
    }

    fn disarm(&mut self) {
        self.0 = None;
    }
}

impl Drop for RestoreStageGuard {
    fn drop(&mut self) {
        if let Some(ref dir) = self.0 {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn copy_file_private(src: &Path, dst: &Path) -> Result<(), String> {
    if let (Ok(c_src), Ok(c_dst)) = (std::fs::canonicalize(src), std::fs::canonicalize(dst)) {
        if c_src == c_dst {
            return Err("Selected backup file is already the active vault file".to_string());
        }
    }
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_name = format!(
        "{}.restore_tmp.{}",
        dst.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        rand::random::<u32>()
    );
    let tmp_path = dst.with_file_name(tmp_name);
    let data = std::fs::read(src).map_err(|e| format!("Failed reading backup file: {}", e))?;
    std::fs::write(&tmp_path, data).map_err(|e| format!("Failed writing restore temp file: {}", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp_path, dst).map_err(|e| {
        let _ = std::fs::remove_file(&tmp_path);
        format!("Failed committing restored file: {}", e)
    })?;
    Ok(())
}

fn copy_dir_files_recursive_sanitized(src_dir: &Path, dst_dir: &Path) -> Result<(), String> {
    if !src_dir.is_dir() {
        return Ok(());
    }
    std::fs::create_dir_all(dst_dir).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src_dir).map_err(|e| e.to_string())?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            copy_dir_files_recursive_sanitized(&path, dst_dir)?;
        } else if path.is_file() {
            if let Some(name) = entry.file_name().to_str() {
                if let Ok(safe) = AppPaths::sanitize_filename(name) {
                    copy_file_private(&path, &dst_dir.join(safe))?;
                }
            }
        }
    }
    Ok(())
}

pub fn restore_backup_from_path_in_dir(
    state: &AppState,
    app_data: &Path,
    backup_path: &Path,
) -> Result<Value, String> {
    let ext = backup_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    let v4_path = app_data.join("armoryvault.v4.enc");
    let timestamp = chrono::Utc::now().timestamp_millis();

    if ext == "enc" {
        if VaultCrypto::is_v4_file(backup_path) {
            if let (Ok(c_src), Ok(c_dst)) =
                (std::fs::canonicalize(backup_path), std::fs::canonicalize(&v4_path))
            {
                if c_src == c_dst {
                    return Err("Selected file is already the active vault file".to_string());
                }
            }
            if v4_path.exists() {
                let _ = copy_file_private(
                    &v4_path,
                    &app_data.join(format!("armoryvault_pre_restore_{}.v4.enc.bak", timestamp)),
                );
            }
            copy_file_private(backup_path, &v4_path)?;

            let unlocked_json = {
                let mut vault_guard = state.vault.lock().map_err(|e| e.to_string())?;
                if !vault_guard.is_locked() {
                    match vault_guard.decrypt_vault() {
                        Ok(json_str) => Some(json_str),
                        Err(_) => {
                            vault_guard.lock();
                            AppPaths::clear_temp_view_dir();
                            None
                        }
                    }
                } else {
                    None
                }
            };

            if let Some(json_str) = unlocked_json {
                let mut db_guard = state.db.lock().map_err(|e| e.to_string())?;
                crate::commands::vault_commands::initialize_unlocked_state(&mut db_guard, &json_str)?;
                return Ok(json!({
                    "success": true,
                    "requiresRelogin": false,
                    "filePath": backup_path.to_string_lossy().to_string(),
                    "type": "v4_enc",
                    "message": "Encrypted v4 vault restored successfully."
                }));
            }

            let mut db_guard = state.db.lock().map_err(|e| e.to_string())?;
            *db_guard = None;
            AppPaths::clear_temp_view_dir();
            return Ok(json!({
                "success": true,
                "requiresRelogin": true,
                "filePath": backup_path.to_string_lossy().to_string(),
                "type": "v4_enc",
                "message": "Encrypted v4 vault restored. Unlock with that vault's password."
            }));
        }

        if VaultCrypto::is_legacy_v2_v3_file(backup_path) {
            return Ok(json!({
                "success": false,
                "requiresLegacyPassword": true,
                "filePath": backup_path.to_string_lossy().to_string(),
                "type": "legacy_enc",
                "message": "Legacy v2/v3 vault detected. Enter its password or recovery code to import into v4."
            }));
        }

        return Err("Selected .enc file is neither a valid v4 vault nor a legacy v2/v3 vault".to_string());
    }

    if ext == "zip" {
        const MAX_ZIP_ENTRIES: usize = 10_000;
        const MAX_ZIP_TOTAL_BYTES: u64 = 512 * 1024 * 1024;

        let file = std::fs::File::open(backup_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        if archive.len() > MAX_ZIP_ENTRIES {
            return Err("Backup archive exceeds maximum supported entry count".to_string());
        }

        // Extract into a staging directory first to validate contents before touching active vault.
        let staging_dir = app_data.join(format!(".restore_stage_{}", timestamp));
        std::fs::create_dir_all(&staging_dir).map_err(|e| e.to_string())?;
        let mut stage_guard = RestoreStageGuard::new(staging_dir.clone());

        let mut found_v4: Option<PathBuf> = None;
        let mut found_legacy: Option<PathBuf> = None;
        let mut total_bytes: u64 = 0;

        for i in 0..archive.len() {
            let item = archive.by_index(i).map_err(|e| e.to_string())?;
            let Some(enclosed) = item.enclosed_name().map(|p| p.to_owned()) else {
                continue;
            };
            let outpath = staging_dir.join(&enclosed);
            if item.is_dir() {
                let _ = std::fs::create_dir_all(&outpath);
            } else {
                if let Some(parent) = outpath.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let remaining = MAX_ZIP_TOTAL_BYTES.saturating_sub(total_bytes);
                let mut limited = std::io::Read::take(item, remaining + 1);
                let mut outfile = std::fs::File::create(&outpath).map_err(|e| e.to_string())?;
                let written = std::io::copy(&mut limited, &mut outfile).map_err(|e| e.to_string())?;
                total_bytes = total_bytes.saturating_add(written);
                if total_bytes > MAX_ZIP_TOTAL_BYTES {
                    return Err("Backup archive exceeds maximum uncompressed size limit".to_string());
                }

                let lower = enclosed.to_string_lossy().to_lowercase();
                if lower.ends_with(".v4.enc") && VaultCrypto::is_v4_file(&outpath) {
                    found_v4 = Some(outpath);
                } else if (lower.ends_with("firearms_inventory.enc") || lower.ends_with(".enc"))
                    && VaultCrypto::is_legacy_v2_v3_file(&outpath)
                {
                    found_legacy = Some(outpath);
                }
            }
        }

        if let Some(v4_staged) = found_v4 {
            if v4_path.exists() {
                let _ = copy_file_private(
                    &v4_path,
                    &app_data.join(format!("armoryvault_pre_restore_{}.v4.enc.bak", timestamp)),
                );
            }
            copy_file_private(&v4_staged, &v4_path)?;

            // Copy staged photos/ and documents/ relative to the staged vault root (or staging_dir).
            let media_root = v4_staged.parent().unwrap_or(&staging_dir);
            for sub in ["photos", "documents"] {
                let preferred = media_root.join(sub);
                let src_sub = if preferred.is_dir() {
                    preferred
                } else {
                    staging_dir.join(sub)
                };
                if src_sub.is_dir() {
                    copy_dir_files_recursive_sanitized(&src_sub, &app_data.join(sub))?;
                }
            }

            // Force clean re-unlock so the restored vault's keys & media stay consistent.
            if let Ok(mut db_guard) = state.db.lock() {
                *db_guard = None;
            }
            if let Ok(mut vault_guard) = state.vault.lock() {
                vault_guard.lock();
            }
            AppPaths::clear_temp_view_dir();
            return Ok(json!({
                "success": true,
                "requiresRelogin": true,
                "filePath": backup_path.to_string_lossy().to_string(),
                "type": "zip",
                "message": "Full v4 backup archive restored. Please unlock your vault."
            }));
        }

        if let Some(legacy_staged) = found_legacy {
            stage_guard.disarm();
            return Ok(json!({
                "success": false,
                "requiresLegacyPassword": true,
                "filePath": legacy_staged.to_string_lossy().to_string(),
                "type": "legacy_enc",
                "message": "Archive contains a legacy v2/v3 vault. Enter its password or recovery code to import."
            }));
        }

        return Err("Backup archive does not contain a recognized ArmoryVault vault file".to_string());
    }

    if state.is_locked() {
        return Err("Unlock your vault before importing SQLite, JSON, or CSV files".to_string());
    }

    // Properly drop `db_guard` BEFORE calling `state.flush_vault()` to prevent mutex deadlock.
    if ext == "sqlite" || ext == "db" || ext == "sqlite3" {
        let count = state.with_db_mut(|conn| Database::import_from_sqlite(conn, backup_path))?;
        state.flush_vault()?;
        return Ok(json!({
            "success": true,
            "requiresRelogin": false,
            "filePath": backup_path.to_string_lossy().to_string(),
            "type": "sqlite",
            "count": count,
            "message": format!("Imported {} records from SQLite database.", count)
        }));
    }

    if ext == "json" {
        let content = std::fs::read_to_string(backup_path).map_err(|e| e.to_string())?;
        let val: Value =
            serde_json::from_str(&content).map_err(|e| format!("Invalid JSON file: {}", e))?;
        state.with_db_mut(|conn| Database::import_json_merge(conn, &val))?;
        state.flush_vault()?;
        return Ok(json!({
            "success": true,
            "requiresRelogin": false,
            "filePath": backup_path.to_string_lossy().to_string(),
            "type": "json",
            "message": "JSON inventory imported into active vault."
        }));
    }

    if ext == "csv" || ext == "tsv" {
        let count = state.with_db_mut(|conn| Database::import_csv(conn, backup_path))?;
        state.flush_vault()?;
        return Ok(json!({
            "success": true,
            "requiresRelogin": false,
            "filePath": backup_path.to_string_lossy().to_string(),
            "type": "csv",
            "count": count,
            "message": format!("Imported {} records from spreadsheet.", count)
        }));
    }

    Err("Unsupported file format. Use .enc, .zip, .sqlite, .db, .json, .csv, or .tsv".to_string())
}

#[tauri::command]
pub fn restore_backup(state: State<AppState>) -> Result<Value, String> {
    let picked = rfd::FileDialog::new()
        .set_title("Select Vault Backup or Database to Restore / Import")
        .add_filter(
            "Supported Files (*.enc, *.zip, *.sqlite, *.db, *.json, *.csv, *.tsv)",
            &["enc", "zip", "sqlite", "db", "sqlite3", "json", "csv", "tsv"],
        )
        .add_filter("Encrypted Vault (*.enc)", &["enc"])
        .add_filter("Full Backup Archive (*.zip)", &["zip"])
        .add_filter("SQLite Database (*.sqlite, *.db, *.sqlite3)", &["sqlite", "db", "sqlite3"])
        .add_filter("JSON Export (*.json)", &["json"])
        .add_filter("Spreadsheets (*.csv, *.tsv)", &["csv", "tsv"])
        .pick_file();

    let backup_path = match picked {
        Some(p) => p,
        None => return Ok(json!({ "canceled": true })),
    };

    restore_backup_from_path_in_dir(&state, &AppPaths::get_app_data_dir(), &backup_path)
}

#[tauri::command]
pub fn import_database(state: State<AppState>) -> Result<Value, String> {
    restore_backup(state)
}

#[tauri::command]
pub fn select_and_save_photo(state: State<AppState>) -> Result<Option<Vec<String>>, String> {
    let picked = rfd::FileDialog::new()
        .set_title("Select Photo")
        .add_filter("Images", &["jpg", "jpeg", "png", "webp", "gif"])
        .pick_files();

    let files = match picked {
        Some(f) if !f.is_empty() => f,
        _ => return Ok(None),
    };

    let vault = state.vault.lock().map_err(|e| e.to_string())?;
    if vault.is_locked() {
        return Err("Vault is locked".to_string());
    }
    let mut saved_paths = Vec::new();

    for src in files {
        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("jpg")
            .to_lowercase();
        let filename = format!(
            "photo_{}_{}.{}",
            chrono::Utc::now().timestamp_millis(),
            rand::random::<u32>(),
            ext
        );
        let bytes = std::fs::read(&src).map_err(|e| format!("Failed reading photo: {}", e))?;
        let saved = MediaManager::save_photo_bytes(&vault, &bytes, &filename)?;
        saved_paths.push(saved);
    }

    if saved_paths.is_empty() {
        Ok(None)
    } else {
        Ok(Some(saved_paths))
    }
}

#[tauri::command]
pub fn select_and_save_document(state: State<AppState>) -> Result<Option<Value>, String> {
    let picked = rfd::FileDialog::new()
        .set_title("Select Document")
        .add_filter("Documents", &["pdf", "jpg", "jpeg", "png"])
        .pick_file();

    let src = match picked {
        Some(f) => f,
        None => return Ok(None),
    };

    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("pdf")
        .to_lowercase();
    let filename = format!("doc_{}.{}", chrono::Utc::now().timestamp_millis(), ext);
    let bytes = std::fs::read(&src).map_err(|e| e.to_string())?;

    let vault = state.vault.lock().map_err(|e| e.to_string())?;
    let saved_path = MediaManager::save_document_bytes(&vault, &bytes, &filename)?;

    let orig_name = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document")
        .to_string();

    Ok(Some(json!({
        "name": orig_name,
        "path": saved_path
    })))
}

#[tauri::command]
pub fn select_csv_file() -> Result<Option<Value>, String> {
    let picked = rfd::FileDialog::new()
        .set_title("Select CSV / TSV / JSON File to Import")
        .add_filter("CSV & Spreadsheets (*.csv, *.tsv, *.txt)", &["csv", "tsv", "txt"])
        .add_filter("JSON Files (*.json)", &["json"])
        .pick_file();

    let path = match picked {
        Some(p) => p,
        None => return Ok(None),
    };

    let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("imported.csv")
        .to_string();

    Ok(Some(json!({
        "name": name,
        "path": path.to_string_lossy().to_string(),
        "content": content
    })))
}

#[tauri::command]
pub fn save_text_file(content: String, default_name: String) -> Result<Option<String>, String> {
    let safe_default = AppPaths::sanitize_filename(&default_name).unwrap_or_else(|_| "export.txt".to_string());
    let ext = Path::new(&safe_default)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("csv");

    let picked = rfd::FileDialog::new()
        .set_title("Export File")
        .set_file_name(&safe_default)
        .add_filter("Export File", &[ext])
        .save_file();

    let Some(output_path) = picked else {
        return Ok(None);
    };

    std::fs::write(&output_path, content).map_err(|e| e.to_string())?;
    Ok(Some(output_path.to_string_lossy().to_string()))
}

#[tauri::command]
pub fn save_qr_image(item_name: String, qr_data_url: String) -> Result<bool, String> {
    let sanitized_name = item_name
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>()
        .to_lowercase();
    let default_name = format!("QR_{}.png", sanitized_name);

    let picked = rfd::FileDialog::new()
        .set_title("Save QR Code")
        .set_file_name(&default_name)
        .add_filter("Images (*.png)", &["png"])
        .save_file();

    let output_path = match picked {
        Some(p) => p,
        None => return Ok(false),
    };

    let clean_base64 = if let Some(idx) = qr_data_url.find(',') {
        &qr_data_url[idx + 1..]
    } else {
        &qr_data_url
    };

    let decoded = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, clean_base64)
        .map_err(|e| e.to_string())?;

    std::fs::write(output_path, decoded).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Opens a confined vault attachment (decrypting into private `.temp_view/` if encrypted;
/// purged on vault lock and startup) using Tauri's OS opener plugin.
#[tauri::command]
pub fn open_external_file(
    file_path: String,
    app_handle: AppHandle,
    state: State<AppState>,
) -> Result<(), String> {
    let requested = AppPaths::normalize_media_path(&file_path);

    let vault = state.vault.lock().map_err(|e| e.to_string())?;
    if vault.is_locked() {
        return Err("Vault is locked".to_string());
    }

    let (bytes, logical) = MediaManager::read_media_bytes(&vault, &requested)?;
    if !MediaManager::is_allowed_open_extension(&logical) {
        return Err("Unsupported or disallowed file extension for external preview".to_string());
    }
    let safe_name = logical
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| AppPaths::sanitize_filename(n).ok())
        .ok_or_else(|| "Invalid attachment filename".to_string())?;

    let temp_path = AppPaths::get_temp_view_dir().join(safe_name);
    std::fs::write(&temp_path, bytes).map_err(|e| format!("Failed preparing preview file: {}", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&temp_path, std::fs::Permissions::from_mode(0o600));
    }

    app_handle
        .opener()
        .open_path(temp_path.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| format!("Failed opening attachment: {}", e))
}

/// Opens strictly validated `https://` or `http://` URLs via Tauri's opener plugin.
#[tauri::command]
pub fn open_url(url: String, app_handle: AppHandle) -> Result<(), String> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err("Only http:// and https:// URLs may be opened externally".to_string());
    }
    app_handle
        .opener()
        .open_url(trimmed.to_string(), None::<&str>)
        .map_err(|e| format!("Failed opening URL: {}", e))
}

#[tauri::command]
pub fn read_file_base64(file_path: String, state: State<AppState>) -> Result<Option<String>, String> {
    let requested = AppPaths::normalize_media_path(&file_path);
    let vault = state.vault.lock().map_err(|e| e.to_string())?;
    let (bytes, _) = MediaManager::read_media_bytes(&vault, &requested)?;
    Ok(Some(base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        bytes,
    )))
}

#[tauri::command]
pub fn read_file_buffer(file_path: String, state: State<AppState>) -> Result<Option<Vec<u8>>, String> {
    let requested = AppPaths::normalize_media_path(&file_path);
    let vault = state.vault.lock().map_err(|e| e.to_string())?;
    let (bytes, _) = MediaManager::read_media_bytes(&vault, &requested)?;
    Ok(Some(bytes))
}

/// Explicit, user-triggered UPC lookup against upcitemdb.com.
#[tauri::command]
pub async fn lookup_upc(upc: String) -> Result<Option<Value>, String> {
    let clean_upc: String = upc.trim().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if clean_upc.is_empty() {
        return Ok(None);
    }
    let url = format!(
        "https://api.upcitemdb.com/prod/trial/lookup?upc={}",
        clean_upc
    );
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;

    let res = match client.get(&url).send().await {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[UPC] Request failed: {}", e);
            return Ok(None);
        }
    };

    if !res.status().is_success() {
        return Ok(None);
    }

    match res.json::<Value>().await {
        Ok(v) => Ok(Some(v)),
        Err(e) => {
            eprintln!("[UPC] JSON parse failed: {}", e);
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_v4_auto_backup_rotation() {
        let temp_dir = std::env::temp_dir().join(format!(
            "av_v4_test_backup_{}",
            rand::random::<u64>()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();

        for i in 1..=7 {
            let fname = format!("ArmoryVault_Backup_2026-08-{:02}.v4.enc", i);
            std::fs::write(temp_dir.join(fname), b"v4-vault").unwrap();
        }

        rotate_backups(&temp_dir, 5);

        let remaining: Vec<_> = std::fs::read_dir(&temp_dir).unwrap().flatten().collect();
        assert_eq!(remaining.len(), 5);
        assert!(!temp_dir.join("ArmoryVault_Backup_2026-08-01.v4.enc").exists());
        assert!(!temp_dir.join("ArmoryVault_Backup_2026-08-02.v4.enc").exists());
        assert!(temp_dir.join("ArmoryVault_Backup_2026-08-07.v4.enc").exists());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn test_zip_backup_and_restore_roundtrip_with_encrypted_media() {
        use crate::storage::InventoryStore;

        let base = std::env::temp_dir().join(format!("av_zip_rt_{}", rand::random::<u64>()));
        let src_data = base.join("src_data");
        let dst_data = base.join("dst_data");
        std::fs::create_dir_all(src_data.join("photos")).unwrap();
        std::fs::create_dir_all(src_data.join("documents")).unwrap();
        std::fs::create_dir_all(&dst_data).unwrap();

        let src_vault_path = src_data.join("armoryvault.v4.enc");
        let src_state = AppState::new(src_vault_path.clone());
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();
        InventoryStore::insert_firearm(
            &conn,
            json!({ "make": "HK", "model": "USP 9", "serial": "HK-24-001", "caliber": "9mm" }),
        )
        .unwrap();
        let initial_json = InventoryStore::export_vault_json(&conn).unwrap();
        {
            let mut v = src_state.vault.lock().unwrap();
            v.setup_vault("BackupPass123!", &initial_json).unwrap();
            MediaManager::save_document_bytes_in_dir(
                &v,
                &src_data.join("documents"),
                b"%PDF-1.7\nReceipt\n%%EOF",
                "receipt.pdf",
            )
            .unwrap();
        }
        *src_state.db.lock().unwrap() = Some(conn);

        let zip_path = base.join("backup.zip");
        let backup_res = create_zip_backup_from_dir(&src_data, &zip_path).unwrap();
        assert_eq!(backup_res["success"], true);
        assert!(zip_path.exists());

        // Restore into a fresh destination directory and verify vault + encrypted attachment restored.
        let dst_vault_path = dst_data.join("armoryvault.v4.enc");
        let dst_state = AppState::new(dst_vault_path.clone());
        let restore_res =
            restore_backup_from_path_in_dir(&dst_state, &dst_data, &zip_path).unwrap();
        assert_eq!(restore_res["success"], true);
        assert_eq!(restore_res["requiresRelogin"], true);
        assert!(dst_state.is_locked());
        assert!(dst_vault_path.exists());
        assert!(dst_data.join("documents").join("receipt.pdf.avenc").exists());

        // Unlock restored vault and decrypt restored attachment.
        let mut restored_vault = VaultCrypto::new(dst_vault_path);
        let decrypted_json = restored_vault.unlock_vault("BackupPass123!").unwrap();
        assert!(decrypted_json.contains("HK-24-001"));
        let (doc_bytes, _) = MediaManager::read_media_bytes_in_dirs(
            &restored_vault,
            &dst_data.join("documents").join("receipt.pdf"),
            &dst_data.join("photos"),
            &dst_data.join("documents"),
        )
        .unwrap();
        assert_eq!(doc_bytes, b"%PDF-1.7\nReceipt\n%%EOF");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_invalid_zip_restore_leaves_active_vault_intact() {
        let base = std::env::temp_dir().join(format!("av_bad_zip_{}", rand::random::<u64>()));
        let app_data = base.join("app_data");
        std::fs::create_dir_all(&app_data).unwrap();

        let vault_path = app_data.join("armoryvault.v4.enc");
        let state = AppState::new(vault_path.clone());
        {
            let mut v = state.vault.lock().unwrap();
            v.setup_vault("IntactVault99!", "{\"firearms\":[]}").unwrap();
        }
        let original_bytes = std::fs::read(&vault_path).unwrap();

        // Build a valid ZIP archive containing only an unrelated text file.
        let bad_zip = base.join("unrelated.zip");
        {
            let f = std::fs::File::create(&bad_zip).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            zw.start_file("readme.txt", SimpleFileOptions::default()).unwrap();
            zw.write_all(b"not a vault").unwrap();
            zw.finish().unwrap();
        }

        let err = restore_backup_from_path_in_dir(&state, &app_data, &bad_zip);
        assert!(err.is_err());
        assert_eq!(std::fs::read(&vault_path).unwrap(), original_bytes);
        assert!(!state.is_locked());

        // Verify no leftover `.restore_stage_*` directories remain.
        let leftover_stages = std::fs::read_dir(&app_data)
            .unwrap()
            .flatten()
            .filter(|e| {
                e.file_name()
                    .to_str()
                    .is_some_and(|n| n.starts_with(".restore_stage_"))
            })
            .count();
        assert_eq!(leftover_stages, 0);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_restore_backup_json_csv_sqlite_no_deadlock_and_persists() {
        use crate::storage::InventoryStore;

        let base = std::env::temp_dir().join(format!("av_imp_dl_{}", rand::random::<u64>()));
        let app_data = base.join("app_data");
        std::fs::create_dir_all(&app_data).unwrap();

        let vault_path = app_data.join("armoryvault.v4.enc");
        let state = AppState::new(vault_path.clone());
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();
        let init_json = InventoryStore::export_vault_json(&conn).unwrap();
        {
            let mut v = state.vault.lock().unwrap();
            v.setup_vault("DeadlockTest99!", &init_json).unwrap();
        }
        *state.db.lock().unwrap() = Some(conn);

        // 1. JSON import into unlocked state (exercises db lock release before flush_vault).
        let json_path = base.join("import.json");
        std::fs::write(
            &json_path,
            r#"{"firearms":[{"make":"Beretta","model":"92FS","serial":"BER-100","caliber":"9mm"}]}"#,
        )
        .unwrap();
        let res_json = restore_backup_from_path_in_dir(&state, &app_data, &json_path).unwrap();
        assert_eq!(res_json["success"], true);
        assert_eq!(res_json["type"], "json");

        // 2. CSV import into unlocked state.
        let csv_path = base.join("import.csv");
        std::fs::write(
            &csv_path,
            "Make,Model,Serial Number,Caliber\nSig Sauer,P226,SIG-226-99,9mm\n",
        )
        .unwrap();
        let res_csv = restore_backup_from_path_in_dir(&state, &app_data, &csv_path).unwrap();
        assert_eq!(res_csv["success"], true);
        assert_eq!(res_csv["count"], 1);

        // 3. SQLite import into unlocked state.
        let sqlite_path = base.join("external.sqlite");
        {
            let ext = rusqlite::Connection::open(&sqlite_path).unwrap();
            ext.execute(
                "CREATE TABLE guns (manufacturer TEXT, model TEXT, serial TEXT, caliber TEXT)",
                [],
            )
            .unwrap();
            ext.execute(
                "INSERT INTO guns VALUES ('Ruger', '10/22', 'RUG-1022', '.22 LR')",
                [],
            )
            .unwrap();
        }
        let res_sql = restore_backup_from_path_in_dir(&state, &app_data, &sqlite_path).unwrap();
        assert_eq!(res_sql["success"], true);
        assert_eq!(res_sql["count"], 1);

        // Confirm all 3 imported firearms flushed cleanly to the encrypted v4 vault on disk.
        let mut verifier = VaultCrypto::new(vault_path);
        let disk_json = verifier.unlock_vault("DeadlockTest99!").unwrap();
        assert!(disk_json.contains("BER-100"));
        assert!(disk_json.contains("SIG-226-99"));
        assert!(disk_json.contains("RUG-1022"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
