pub mod commands;
pub mod crypto;
pub mod storage;

use commands::*;
use storage::AppPaths;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    {
        // Prevent WebKitGTK 2.42+ DMA-BUF heap corruption crashes on affected GPU drivers.
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            // SAFETY: Called at process startup before secondary threads are spawned.
            unsafe {
                std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
            }
        }
    }

    // Clear any leftover decrypted temporary attachment previews or interrupted restore staging.
    AppPaths::clear_temp_view_dir();
    AppPaths::cleanup_stale_restore_stages();

    let v4_vault_path = AppPaths::get_v4_vault_path();
    let initial_state = AppState::new(v4_vault_path);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_uri_scheme_protocol("local-file", |ctx, req| {
            storage::LocalFileProtocol::handle_request(ctx.app_handle(), req)
        })
        .manage(initial_state)
        .setup(|app| {
            #[cfg(target_os = "macos")]
            {
                use tauri::menu::Menu;
                let menu = Menu::default(app.handle())?;
                app.set_menu(menu)?;
            }
            #[cfg(not(target_os = "macos"))]
            let _ = app;
            Ok(())
        })
        .on_window_event(|_window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                AppPaths::clear_temp_view_dir();
            }
        })
        .invoke_handler(tauri::generate_handler![
            // Vault & Authentication (v4 Argon2id + AES-256-GCM)
            is_vault_setup,
            has_legacy_vault,
            is_vault_locked,
            setup_vault,
            migrate_legacy_vault,
            import_legacy_vault_file,
            unlock_vault,
            unlock_with_recovery_code,
            change_password,
            regenerate_recovery_key,
            lock_vault,
            get_recovery_code,
            // Firearms
            get_firearms,
            add_firearm,
            update_firearm,
            delete_firearm,
            // Ammunition
            get_ammo,
            add_ammo,
            update_ammo,
            delete_ammo,
            // Accessories
            get_accessories,
            add_accessory,
            update_accessory,
            delete_accessory,
            // Reloading Components & Handload Batch Manufacturing
            get_components,
            add_component,
            update_component,
            delete_component,
            manufacture_handload_batch,
            // Custom SKUs Catalog
            get_skus,
            save_skus,
            delete_sku,
            export_skus_catalog,
            import_skus_catalog,
            // Storage Locations
            get_storage_locations,
            add_storage_location,
            update_storage_location,
            delete_storage_location,
            // Activity Log
            get_activity_log,
            // Maintenance & Range Sessions
            complete_maintenance_task,
            log_range_session,
            get_custom_schedule_presets,
            save_custom_schedule_presets,
            // Batch Imports
            import_firearms_batch,
            import_ammo_batch,
            import_accessories_batch,
            import_components_batch,
            // Config / Preferences
            get_config,
            set_config,
            // Media, Documents & Files
            save_base64_photo,
            save_base64_document,
            save_photo,
            save_document,
            select_and_save_photo,
            select_and_save_document,
            select_csv_file,
            save_text_file,
            save_qr_image,
            open_external_file,
            open_url,
            read_file_base64,
            read_file_buffer,
            lookup_upc,
            // Backups & Restore
            get_backup_folder,
            select_backup_folder,
            create_zip_backup,
            restore_backup,
            import_database,
            // Native In-Process PDF Reports
            generate_work_order,
            generate_armory_binder,
            generate_bill_of_sale,
            generate_insurance_report
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
