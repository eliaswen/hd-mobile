//! hd-mobile: patch Hay Day and run hd-server on the same Android phone.
//!
//! All logic lives here in Rust; the Kotlin plugin only reaches Android APIs
//! that have no Rust route (see `platform`).

mod app;
mod assets;
mod backup;
mod commands;
mod farms;
mod idle;
mod logging;
mod message;
mod migration;
mod paths;
mod platform;
mod server;
mod settings;
mod setup;
mod signing;
mod snapshot;
mod steps;
mod storage;
mod update;

use std::sync::Arc;
use std::time::Duration;

use tauri::{Emitter, Manager};

use crate::app::App;
use crate::paths::Paths;
use crate::platform::Platform;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (logs, log_control) = logging::init(settings::LogLevel::Info);
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_hd_android::init())
        .setup(move |app| {
            let handle = app.handle();
            // On Android `app_data_dir` is the package's data directory;
            // `files/` under it is `Context.getFilesDir()`.
            let data = handle.path().app_data_dir()?;
            let files = if cfg!(target_os = "android") { data.join("files") } else { data };
            let cache = handle.path().app_cache_dir()?;
            tracing::info!(files = %files.display(), cache = %cache.display(), "storage");
            let paths = Paths::new(files, cache);

            #[cfg(target_os = "android")]
            let platform: Arc<dyn Platform> = Arc::new(platform::Android(handle.clone()));
            #[cfg(not(target_os = "android"))]
            let platform: Arc<dyn Platform> = Arc::new(platform::Desktop);

            if let Err(error) = paths.migrate_picked_apk() {
                tracing::warn!(%error, "could not migrate cached original APK");
            }
            migration::recover(&paths)?;
            backup::recover_accounts(&paths)?;
            update::clean_startup(&paths);
            let state = App::new(paths, platform, Arc::clone(&logs), log_control);
            forward_events(handle, &state);
            app.manage(state);
            tracing::info!(version = env!("CARGO_PKG_VERSION"), "hd-mobile started");
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::setup_state,
            commands::redo_step,
            commands::pick_apk,
            commands::run_resources,
            commands::run_patch,
            commands::install_game,
            commands::cancel_install,
            commands::request_uninstall,
            commands::install_permission,
            commands::open_install_permission,
            commands::open_url,
            commands::game_status,
            commands::server_start,
            commands::server_stop,
            commands::launch_game,
            commands::server_status,
            commands::get_settings,
            commands::update_settings,
            commands::set_telemetry,
            commands::get_update_check,
            commands::set_update_check,
            commands::get_auto_download,
            commands::set_auto_download,
            commands::update_ready,
            commands::download_update,
            commands::cancel_update_download,
            commands::check_update,
            commands::server_release_notes,
            commands::install_update,
            commands::list_assets,
            commands::read_asset,
            commands::save_asset,
            commands::revert_asset,
            commands::logs_since,
            commands::export_logs,
            commands::backup_export,
            commands::backup_pick,
            commands::backup_import,
            commands::backup_discard,
            commands::snapshot_settings,
            commands::set_snapshot_settings,
            commands::snapshot_status,
            commands::snapshot_list,
            commands::snapshot_latest,
            commands::snapshot_create,
            commands::snapshot_delete,
            commands::snapshot_restore,
            commands::storage_breakdown,
            commands::storage_cleanup,
            commands::storage_clear_captures,
            commands::farm_list,
            commands::farm_create,
            commands::farm_duplicate,
            commands::farm_rename,
            commands::farm_select,
            commands::farm_archive,
            commands::storage_migrate,
        ])
        .run(tauri::generate_context!());
    if let Err(error) = result {
        tracing::error!(%error, "the app stopped with an error");
    }
}

/// Push server status changes and new log lines to the UI as events.
fn forward_events(handle: &tauri::AppHandle, state: &App) {
    let app = handle.clone();
    let mut status = state.server.subscribe();
    tauri::async_runtime::spawn(async move {
        while status.changed().await.is_ok() {
            let current = status.borrow_and_update().clone();
            let _ = app.emit("server-status", current);
        }
    });

    let app = handle.clone();
    let logs = Arc::clone(&state.logs);
    tauri::async_runtime::spawn(async move {
        let mut next = 0;
        loop {
            logs.changed().await;
            // Batch bursts into one event.
            tokio::time::sleep(Duration::from_millis(200)).await;
            let lines = logs.since(next);
            if let Some(last) = lines.last() {
                next = last.seq + 1;
                let _ = app.emit("log-lines", lines);
            }
        }
    });
}
