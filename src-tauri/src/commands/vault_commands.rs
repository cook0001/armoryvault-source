use crate::crypto::VaultCrypto;
use crate::storage::{AppPaths, Database, InventoryStore, MediaManager};
use rusqlite::Connection;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::State;

pub struct AppState {
    pub vault: Mutex<VaultCrypto>,
    pub db: Mutex<Option<Connection>>,
}

impl AppState {
    pub fn new(vault_path: PathBuf) -> Self {
        Self {
            vault: Mutex::new(VaultCrypto::new(vault_path)),
            db: Mutex::new(None),
        }
    }

    pub fn with_db<F, R>(&self, f: F) -> Result<R, String>
    where
        F: FnOnce(&Connection) -> Result<R, String>,
    {
        let db_guard = self.db.lock().map_err(|e| e.to_string())?;
        let conn = db_guard
            .as_ref()
            .ok_or_else(|| "Vault is locked or uninitialized".to_string())?;
        f(conn)
    }

    pub fn with_db_mut<F, R>(&self, f: F) -> Result<R, String>
    where
        F: FnOnce(&mut Connection) -> Result<R, String>,
    {
        let mut db_guard = self.db.lock().map_err(|e| e.to_string())?;
        let conn = db_guard
            .as_mut()
            .ok_or_else(|| "Vault is locked or uninitialized".to_string())?;
        f(conn)
    }

    /// Exports the in-memory database into the unified v4 encrypted vault and triggers auto-backup.
    pub fn flush_vault(&self) -> Result<(), String> {
        let json_str = {
            let db_guard = self.db.lock().map_err(|e| e.to_string())?;
            let conn = db_guard.as_ref().ok_or_else(|| "Vault is locked".to_string())?;
            InventoryStore::export_vault_json(conn)?
        };
        {
            let vault = self.vault.lock().map_err(|e| e.to_string())?;
            vault.encrypt_vault(&json_str)?;
        }
        let _ = crate::commands::system_commands::perform_auto_backup();
        Ok(())
    }

    pub fn is_locked(&self) -> bool {
        self.vault.lock().map(|v| v.is_locked()).unwrap_or(true)
    }
}

pub fn initialize_unlocked_state(
    db_guard: &mut Option<Connection>,
    decrypted_json: &str,
) -> Result<(), String> {
    let mut conn = Connection::open_in_memory()
        .map_err(|e| format!("Failed to create in-memory database: {}", e))?;
    Database::init(&conn).map_err(|e| format!("Failed to initialize database schema: {}", e))?;

    let root_val: Value =
        serde_json::from_str(decrypted_json).map_err(|e| format!("Invalid vault JSON: {}", e))?;
    Database::import_json(&mut conn, &root_val)?;

    *db_guard = Some(conn);
    Ok(())
}

/// Helper to merge a legacy v2/v3 `.enc` file plus optional adjacent `activity_log.enc`
/// and `skus_database.enc` sidecars into an active SQLite connection.
pub fn merge_legacy_v2_v3_into_conn(
    conn: &mut Connection,
    legacy_path: &Path,
    legacy_secret: &str,
    use_recovery_code: bool,
    preserve_ids: bool,
) -> Result<(), String> {
    let (main_json, legacy_mk) =
        VaultCrypto::decrypt_legacy_v2_v3_file(legacy_path, legacy_secret, use_recovery_code)?;
    let main_val: Value = serde_json::from_str(&main_json)
        .map_err(|e| format!("Invalid legacy vault JSON: {}", e))?;
    if preserve_ids {
        Database::import_json(conn, &main_val)?;
    } else {
        Database::import_json_merge(conn, &main_val)?;
    }

    if let Some(parent) = legacy_path.parent() {
        let act_path = parent.join("activity_log.enc");
        if let Ok(Some(act_json)) = VaultCrypto::decrypt_legacy_sidecar(&act_path, &legacy_mk) {
            if let Ok(act_val) = serde_json::from_str::<Value>(&act_json) {
                if preserve_ids {
                    let _ = Database::import_json(conn, &act_val);
                } else {
                    let _ = Database::import_json_merge(conn, &act_val);
                }
            }
        }
        let sku_path = parent.join("skus_database.enc");
        if let Ok(Some(sku_json)) = VaultCrypto::decrypt_legacy_sidecar(&sku_path, &legacy_mk) {
            if let Ok(sku_val) = serde_json::from_str::<Value>(&sku_json) {
                if preserve_ids {
                    let _ = Database::import_json(conn, &sku_val);
                } else {
                    let _ = Database::import_json_merge(conn, &sku_val);
                }
            }
        }
    }

    Ok(())
}

#[tauri::command]
pub fn is_vault_setup(state: State<AppState>) -> bool {
    state.vault.lock().map(|v| v.is_vault_setup()).unwrap_or(false)
}

#[tauri::command]
pub fn has_legacy_vault(state: State<AppState>) -> bool {
    let has_v4 = state.vault.lock().map(|v| v.is_vault_setup()).unwrap_or(false);
    !has_v4 && AppPaths::get_legacy_enc_path().exists()
}

#[tauri::command]
pub fn is_vault_locked(state: State<AppState>) -> bool {
    state.is_locked()
}

#[tauri::command]
pub fn setup_vault(password: String, state: State<AppState>) -> Result<String, String> {
    let conn = Connection::open_in_memory()
        .map_err(|e| format!("Failed to create in-memory database: {}", e))?;
    Database::init(&conn).map_err(|e| format!("Failed to initialize database schema: {}", e))?;

    let initial_json = InventoryStore::export_vault_json(&conn)?;
    let recovery_code = {
        let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
        let code = vault.setup_vault(&password, &initial_json)?;
        // Encrypt any pre-existing plaintext media files in photos/ or documents/.
        MediaManager::encrypt_existing_plaintext_media(&vault);
        code
    };

    let mut db_guard = state.db.lock().map_err(|e| e.to_string())?;
    *db_guard = Some(conn);
    Ok(recovery_code)
}

/// One-way migration of an existing local legacy v2/v3 vault into the new v4 Argon2id format.
/// Archives the legacy `.enc` files under `legacy_v3_archive/` and encrypts existing attachments.
#[tauri::command]
pub fn migrate_legacy_vault(
    legacy_secret: String,
    use_recovery_code: bool,
    new_password: String,
    state: State<AppState>,
) -> Result<String, String> {
    let legacy_path = AppPaths::get_legacy_enc_path();
    if !legacy_path.exists() {
        return Err("No legacy v2/v3 vault file found to migrate".to_string());
    }

    let mut conn = Connection::open_in_memory()
        .map_err(|e| format!("Failed to create in-memory database: {}", e))?;
    Database::init(&conn).map_err(|e| format!("Failed to initialize database schema: {}", e))?;

    merge_legacy_v2_v3_into_conn(&mut conn, &legacy_path, &legacy_secret, use_recovery_code, true)?;
    let v4_json = InventoryStore::export_vault_json(&conn)?;

    let recovery_code = {
        let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
        let code = vault.setup_vault(&new_password, &v4_json)?;
        MediaManager::encrypt_existing_plaintext_media(&vault);
        code
    };

    // Archive legacy `.enc` files instead of leaving active plaintext/legacy clutter.
    let app_data = AppPaths::get_app_data_dir();
    let archive_dir = app_data.join("legacy_v3_archive");
    let _ = std::fs::create_dir_all(&archive_dir);
    for fname in ["firearms_inventory.enc", "activity_log.enc", "skus_database.enc"] {
        let src = app_data.join(fname);
        if src.exists() {
            let _ = std::fs::rename(&src, archive_dir.join(fname));
        }
    }

    {
        let mut db_guard = state.db.lock().map_err(|e| e.to_string())?;
        *db_guard = Some(conn);
    }

    let _ = crate::commands::system_commands::perform_auto_backup();
    Ok(recovery_code)
}

/// Imports records from any picked legacy v2/v3 `.enc` file into the currently unlocked v4 vault.
#[tauri::command]
pub fn import_legacy_vault_file(
    file_path: String,
    legacy_secret: String,
    use_recovery_code: bool,
    state: State<AppState>,
) -> Result<Value, String> {
    let path = PathBuf::from(&file_path);
    if !path.exists() {
        return Err("Selected legacy vault file not found".to_string());
    }

    state.with_db_mut(|conn| {
        merge_legacy_v2_v3_into_conn(conn, &path, &legacy_secret, use_recovery_code, false)
    })?;

    // If the legacy file came from a `.restore_stage_*` archive inside app_data,
    // encrypt any sibling photos/ or documents/ into the active vault media dirs and clean up staging.
    let app_data = AppPaths::get_app_data_dir();
    if let (Ok(canon_path), Ok(canon_app)) =
        (std::fs::canonicalize(&path), std::fs::canonicalize(&app_data))
    {
        if canon_path.starts_with(&canon_app) {
            let mut stage_dir: Option<PathBuf> = None;
            let mut cur = canon_path.parent();
            while let Some(dir) = cur {
                if dir
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with(".restore_stage_"))
                {
                    stage_dir = Some(dir.to_path_buf());
                    break;
                }
                if dir == canon_app {
                    break;
                }
                cur = dir.parent();
            }

            if let Some(staged_root) = stage_dir {
                if let Ok(vault) = state.vault.lock() {
                    if !vault.is_locked() {
                        let legacy_root = canon_path.parent().unwrap_or(&staged_root);
                        for (sub, is_photo) in [("photos", true), ("documents", false)] {
                            let pref = legacy_root.join(sub);
                            let src_sub = if pref.is_dir() {
                                pref
                            } else {
                                staged_root.join(sub)
                            };
                            if src_sub.is_dir() {
                                if let Ok(entries) = std::fs::read_dir(&src_sub) {
                                    for entry in entries.flatten() {
                                        let ep = entry.path();
                                        if ep.is_file() {
                                            if let Some(fname) = ep.file_name().and_then(|n| n.to_str()) {
                                                if let Ok(bytes) = std::fs::read(&ep) {
                                                    if is_photo {
                                                        let _ = MediaManager::save_photo_bytes(&vault, &bytes, fname);
                                                    } else {
                                                        let _ = MediaManager::save_document_bytes(&vault, &bytes, fname);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                let _ = std::fs::remove_dir_all(&staged_root);
            }
        }
    }

    state.flush_vault()?;

    Ok(json!({
        "success": true,
        "message": "Legacy v2/v3 vault imported into your v4 encrypted vault."
    }))
}

#[tauri::command]
pub fn unlock_vault(password: String, state: State<AppState>) -> Result<bool, String> {
    let decrypted_json = {
        let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
        let json = vault.unlock_vault(&password)?;
        MediaManager::encrypt_existing_plaintext_media(&vault);
        json
    };

    let mut db_guard = state.db.lock().map_err(|e| e.to_string())?;
    if let Err(e) = initialize_unlocked_state(&mut db_guard, &decrypted_json) {
        if let Ok(mut vault) = state.vault.lock() {
            vault.lock();
        }
        return Err(e);
    }
    Ok(true)
}

#[tauri::command]
pub fn unlock_with_recovery_code(code: String, state: State<AppState>) -> Result<bool, String> {
    let decrypted_json = {
        let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
        let json = vault.unlock_with_recovery_code(&code)?;
        MediaManager::encrypt_existing_plaintext_media(&vault);
        json
    };

    let mut db_guard = state.db.lock().map_err(|e| e.to_string())?;
    if let Err(e) = initialize_unlocked_state(&mut db_guard, &decrypted_json) {
        if let Ok(mut vault) = state.vault.lock() {
            vault.lock();
        }
        return Err(e);
    }
    Ok(true)
}

#[tauri::command]
pub fn change_password(
    current_password: String,
    new_password: String,
    regenerate_recovery_key: Option<bool>,
    state: State<AppState>,
) -> Result<Value, String> {
    let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
    if vault.is_locked() {
        return Err("Vault must be unlocked first".to_string());
    }
    let new_code = vault.change_password(
        &current_password,
        &new_password,
        regenerate_recovery_key.unwrap_or(false),
    )?;
    Ok(json!({
        "success": true,
        "newRecoveryCode": new_code
    }))
}

#[tauri::command]
pub fn regenerate_recovery_key(
    current_password: String,
    state: State<AppState>,
) -> Result<Value, String> {
    let mut vault = state.vault.lock().map_err(|e| e.to_string())?;
    if vault.is_locked() {
        return Err("Vault must be unlocked first".to_string());
    }
    let new_code = vault.regenerate_recovery_key(&current_password)?;
    Ok(json!({
        "success": true,
        "newRecoveryCode": new_code
    }))
}

#[tauri::command]
pub fn lock_vault(state: State<AppState>) -> Result<(), String> {
    if !state.is_locked() {
        let _ = state.flush_vault();
    }
    if let Ok(mut db_guard) = state.db.lock() {
        *db_guard = None;
    }
    if let Ok(mut vault) = state.vault.lock() {
        vault.lock();
    }
    AppPaths::clear_temp_view_dir();
    Ok(())
}

#[tauri::command]
pub fn get_recovery_code(state: State<AppState>) -> Option<String> {
    state.vault.lock().ok().and_then(|v| v.get_recovery_code())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::InventoryStore;

    #[test]
    fn test_app_state_full_crud_flush_lock_and_reload_persistence() {
        let base = std::env::temp_dir().join(format!("av_state_test_{}", rand::random::<u64>()));
        std::fs::create_dir_all(&base).unwrap();
        let vault_path = base.join("armoryvault.v4.enc");

        let state = AppState::new(vault_path.clone());
        let conn = Connection::open_in_memory().unwrap();
        Database::init(&conn).unwrap();
        let initial_json = InventoryStore::export_vault_json(&conn).unwrap();
        {
            let mut vault = state.vault.lock().unwrap();
            vault.setup_vault("FullTestPass123!", &initial_json).unwrap();
        }
        *state.db.lock().unwrap() = Some(conn);

        // Exercise CRUD across collections + config + custom schedule presets.
        state
            .with_db(|conn| {
                let fid = InventoryStore::insert_firearm(
                    conn,
                    json!({
                        "make": "CZ",
                        "model": "Shadow 2",
                        "serial": "CZ-99881",
                        "caliber": "9mm Luger",
                        "type": "Handgun",
                        "purchase_price": 1299.0
                    }),
                )
                .map_err(|e| e.to_string())?;
                assert!(fid > 0);
                InventoryStore::insert_ammo(
                    conn,
                    json!({
                        "brand": "Federal",
                        "caliber": "9mm Luger",
                        "grain": 124,
                        "count": 1000
                    }),
                )
                .map_err(|e| e.to_string())?;
                InventoryStore::insert_component(
                    conn,
                    json!({
                        "type": "Powder",
                        "brand": "Hodgdon",
                        "model": "CFE Pistol",
                        "quantity": 1.0,
                        "weightUnit": "lbs"
                    }),
                )
                .map_err(|e| e.to_string())?;
                InventoryStore::insert_accessory(
                    conn,
                    json!({
                        "name": "Trijicon SRO",
                        "category": "Optic",
                        "quantity": 1,
                        "mounts": [{ "firearmId": fid, "quantity": 1 }]
                    }),
                )
                .map_err(|e| e.to_string())?;
                let mut skus = serde_json::Map::new();
                skus.insert(
                    "029465088828".to_string(),
                    json!({ "brand": "Federal", "caliber": "9mm Luger", "grain": 124 }),
                );
                InventoryStore::save_skus(conn, skus).map_err(|e| e.to_string())?;
                InventoryStore::insert_activity_log(
                    conn,
                    json!({ "timestamp": "2026-11-28T19:00:00Z", "action": "ADD_FIREARM", "details": "CZ Shadow 2" }),
                )
                .map_err(|e| e.to_string())?;
                InventoryStore::save_storage_location(
                    conn,
                    json!({ "name": "Primary Safe", "type": "Safe", "capacity": 12 }),
                )
                .map_err(|e| e.to_string())?;
                InventoryStore::set_config(conn, "currency", &json!("USD"))
                    .map_err(|e| e.to_string())?;
                InventoryStore::save_custom_schedule_presets(
                    conn,
                    json!([{ "id": "custom_1", "name": "Bolt Inspection", "intervalRounds": 500 }]),
                )?;
                Ok(())
            })
            .unwrap();

        state.flush_vault().unwrap();

        // Lock and verify memory is cleared.
        *state.db.lock().unwrap() = None;
        state.vault.lock().unwrap().lock();
        assert!(state.is_locked());
        assert!(state.with_db(|_| Ok(())).is_err());

        // Reload in a brand-new AppState from disk and verify every record & config persisted.
        let reloaded = AppState::new(vault_path);
        let decrypted = reloaded
            .vault
            .lock()
            .unwrap()
            .unlock_vault("FullTestPass123!")
            .unwrap();
        {
            let mut db_guard = reloaded.db.lock().unwrap();
            initialize_unlocked_state(&mut db_guard, &decrypted).unwrap();
        }

        reloaded
            .with_db(|conn| {
                let firearms = InventoryStore::get_firearms(conn).map_err(|e| e.to_string())?;
                assert_eq!(firearms.len(), 1);
                assert_eq!(firearms[0]["serial"], "CZ-99881");

                let ammo = InventoryStore::get_ammo(conn).map_err(|e| e.to_string())?;
                assert_eq!(ammo.len(), 1);
                assert_eq!(ammo[0]["count"], 1000);

                let comps = InventoryStore::get_components(conn).map_err(|e| e.to_string())?;
                assert_eq!(comps.len(), 1);
                assert_eq!(comps[0]["model"], "CFE Pistol");

                let accs = InventoryStore::get_accessories(conn).map_err(|e| e.to_string())?;
                assert_eq!(accs.len(), 1);
                assert_eq!(accs[0]["name"], "Trijicon SRO");

                let skus = InventoryStore::get_skus(conn).map_err(|e| e.to_string())?;
                assert_eq!(skus.len(), 1);
                assert_eq!(skus["029465088828"]["brand"], "Federal");

                let logs = InventoryStore::get_activity_log(conn).map_err(|e| e.to_string())?;
                assert_eq!(logs.len(), 1);
                assert_eq!(logs[0]["action"], "ADD_FIREARM");

                let locs = InventoryStore::get_storage_locations(conn).map_err(|e| e.to_string())?;
                assert_eq!(locs.len(), 1);
                assert_eq!(locs[0]["name"], "Primary Safe");

                let currency =
                    InventoryStore::get_config(conn, "currency").map_err(|e| e.to_string())?;
                assert_eq!(currency, Some(json!("USD")));

                let presets = InventoryStore::get_custom_schedule_presets(conn)?;
                assert_eq!(presets.as_array().unwrap().len(), 1);
                assert_eq!(presets[0]["name"], "Bolt Inspection");
                Ok(())
            })
            .unwrap();

        let _ = std::fs::remove_dir_all(&base);
    }
}
