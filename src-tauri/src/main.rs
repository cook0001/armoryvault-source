// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    #[cfg(target_os = "linux")]
    {
        // WebKitGTK 2.42+ on Linux can encounter heap corruption / DMA-BUF crashes with certain GPUs/drivers.
        // Disabling the DMA-BUF renderer prevents WebKitWebProcess crashes ("free(): corrupted unsorted chunks").
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            // SAFETY: Called at the very start of main before any secondary threads are spawned.
            unsafe {
                std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
            }
        }
    }

    armoryvault_desktop_tauri_lib::run()
}

