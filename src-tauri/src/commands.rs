//! The commands the UI calls. Each failure is logged in full and returned as
//! a message the UI translates.

use std::io::Write;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};

use crate::app::App;
use crate::assets::{self, AssetFile, AssetText};
use crate::backup;
use crate::logging::LogLine;
use crate::message::{Failure, Message};
use crate::server::{NotificationText, ServerStatus};
use crate::settings::ServerSettings;
use crate::setup::{ApkVerdict, Files, GameStatus, Outdated, PatchRecord, ResourcesRecord, SetupRecords, Step};
use crate::steps::{
    self, APP_VERSION, BUILD, DUMPER_VERSION, Forward, InstallOutcome, PATCHER_VERSION, SERVER_VERSION, SessionEnd, Sink,
};
use crate::update::{self, Release, UpdateOutcome};

type CmdResult<T> = std::result::Result<T, Failure>;

/// Log the whole error chain and hand the UI a message it can translate.
fn fail(context: &str, error: anyhow::Error) -> Failure {
    tracing::error!(error = format!("{error:#}"), "{context}");
    Failure::from(&error)
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| anyhow!("the task stopped unexpectedly: {e}"))?
}

fn progress_sink<R: Runtime>(app: &AppHandle<R>) -> Sink {
    let app = app.clone();
    Arc::new(move |event| {
        let _ = app.emit("setup-progress", event);
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Versions {
    app: &'static str,
    patcher: &'static str,
    dumper: &'static str,
    server: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    versions: Versions,
    is_android: bool,
    device_abis: Vec<String>,
    device_abis_error: Option<String>,
    device: Option<crate::platform::DeviceInfo>,
    settings_error: Option<String>,
}

#[tauri::command]
pub async fn app_info(state: State<'_, App>) -> CmdResult<AppInfo> {
    let (device_abis, device_abis_error) = match state.platform.supported_abis() {
        Ok(abis) => (abis, None),
        Err(e) => (Vec::new(), Some(format!("{e:#}"))),
    };
    Ok(AppInfo {
        versions: Versions {
            app: APP_VERSION,
            patcher: PATCHER_VERSION,
            dumper: DUMPER_VERSION,
            server: SERVER_VERSION,
        },
        is_android: state.platform.is_android(),
        device_abis,
        device_abis_error,
        device: state.platform.device_info().ok(),
        settings_error: state.settings_error.clone(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupView {
    step: Step,
    records: SetupRecords,
    files: Files,
    outdated: Outdated,
    server_running: bool,
}

async fn setup_view(state: &App) -> SetupView {
    let records = state.settings().setup;
    let files = state.files();
    SetupView {
        step: records.next_step(files, &BUILD),
        outdated: records.outdated(&BUILD),
        records,
        files,
        server_running: state.server.is_running().await,
    }
}

#[tauri::command]
pub async fn setup_state(state: State<'_, App>) -> CmdResult<SetupView> {
    Ok(setup_view(&state).await)
}

#[tauri::command]
pub async fn redo_step(state: State<'_, App>, step: Step) -> CmdResult<SetupView> {
    let _busy = state.begin("Settings").map_err(|e| fail("settings", e))?;
    state
        .update(|s| s.setup.redo(step))
        .map_err(|e| fail("redo step", e))?;
    tracing::info!(?step, "step will run again");
    Ok(setup_view(&state).await)
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PickOutcome {
    Cancelled,
    Checked { verdict: ApkVerdict },
}

fn device_abis(state: &App) -> Result<Vec<String>> {
    if state.platform.is_android() {
        state.platform.supported_abis()
    } else {
        // Desktop UI work: accept every ABI the patcher knows.
        Ok(vec!["arm64-v8a".into(), "x86".into(), "armeabi-v7a".into()])
    }
}

/// The last path segment, for display.
fn display_name(path: &FilePath) -> String {
    let text = match path {
        FilePath::Path(p) => return p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        // Document ids are percent-encoded paths such as
        // `raw%3A%2Fstorage%2F...%2Fhayday.apk`: decode, then take the tail.
        FilePath::Url(u) => percent_decode(u.path()),
    };
    text.rsplit(['/', ':']).next().unwrap_or(&text).to_string()
}

fn percent_decode(s: &str) -> String {
    fn hex(b: u8) -> Option<u8> {
        (b as char).to_digit(16).map(|d| d as u8)
    }
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
        {
            out.push(hi << 4 | lo);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[tauri::command]
pub async fn pick_apk<R: Runtime>(app: AppHandle<R>, state: State<'_, App>) -> CmdResult<PickOutcome> {
    let _busy = state.begin("Pick the APK").map_err(|e| fail("pick", e))?;
    let abis = device_abis(&state).map_err(|e| fail("device ABIs", e))?;
    let dialog_app = app.clone();
    let picked = blocking(move || {
        Ok(dialog_app
            .dialog()
            .file()
            .add_filter("Android app (APK)", &["apk"])
            .blocking_pick_file())
    })
    .await
    .map_err(|e| fail("file picker", e))?;
    let Some(picked) = picked else {
        return Ok(PickOutcome::Cancelled);
    };
    let name = match &picked {
        FilePath::Url(url) => state.platform.display_name(url.as_str()),
        FilePath::Path(_) => None,
    }
    .unwrap_or_else(|| display_name(&picked));
    tracing::info!(%name, "APK picked");
    let dest = state.paths.picked_apk();
    let sink = progress_sink(&app);
    let fs_app = app.clone();
    let result = blocking(move || {
        let mut options = OpenOptions::new();
        options.read(true);
        let file = fs_app
            .fs()
            .open(picked, options)
            .context("opening the picked file")?;
        let size = file.metadata().ok().map(|m| m.len()).filter(|n| *n > 0);
        let mut forward = Forward::new("copy", sink);
        forward.report(Message::CopyingApk);
        steps::pick_apk(file, size, &dest, &abis, &mut forward)
    })
    .await;
    let (size, verdict) = result.map_err(|e| fail("pick APK", e))?;
    tracing::info!(?verdict, "APK checked");
    if let Some(record) = steps::picked_record(name, size, &verdict) {
        state
            .update(|s| s.setup.picked(record))
            .map_err(|e| fail("save", e))?;
    }
    Ok(PickOutcome::Checked { verdict })
}

#[tauri::command]
pub async fn run_resources<R: Runtime>(app: AppHandle<R>, state: State<'_, App>) -> CmdResult<ResourcesRecord> {
    let _busy = state.begin("Generate resources").map_err(|e| fail("resources", e))?;
    if state.server.is_running().await {
        return Err(fail(
            "resources",
            anyhow!(Message::StopServerForResources),
        ));
    }
    let apk = state.paths.picked_apk();
    if state.settings().setup.apk.is_none() || !apk.is_file() {
        return Err(fail("resources", anyhow!(Message::PickApkFirst)));
    }
    let paths = state.paths.clone();
    let sink = progress_sink(&app);
    let record = blocking(move || steps::resources(&paths, &apk, &mut Forward::new("resources", sink)))
        .await
        .map_err(|e| fail("generate resources", e))?;
    state
        .update(|s| s.setup.resources_done(record.clone()))
        .map_err(|e| fail("save", e))?;
    finish_if_done(&state);
    Ok(record)
}

#[tauri::command]
pub async fn run_patch<R: Runtime>(app: AppHandle<R>, state: State<'_, App>) -> CmdResult<PatchRecord> {
    let _busy = state.begin("Patch").map_err(|e| fail("patch", e))?;
    let apk = state.paths.picked_apk();
    let Some(picked) = state.settings().setup.apk.filter(|_| apk.is_file()) else {
        return Err(fail("patch", anyhow!(Message::PickApkFirst)));
    };
    let paths = state.paths.clone();
    let sink = progress_sink(&app);
    let record = blocking(move || steps::patch(&paths, &apk, picked.abis, &mut Forward::new("patch", sink)))
        .await
        .map_err(|e| fail("patch", e))?;
    state
        .update(|s| s.setup.patched(record.clone()))
        .map_err(|e| fail("save", e))?;
    Ok(record)
}

/// Delete the patched APK once every step is done. The original stays in files
/// so setup can run again after an update without asking for it.
fn finish_if_done(state: &App) {
    if state.settings().setup.next_step(state.files(), &BUILD) == Step::Done {
        state.remove_patched_apk();
    }
}

#[tauri::command]
pub async fn install_game(state: State<'_, App>) -> CmdResult<InstallOutcome> {
    let _busy = state.begin("Install").map_err(|e| fail("install", e))?;
    let Some(patch) = state.settings().setup.patch else {
        return Err(fail("install", anyhow!(Message::PatchFirst)));
    };
    let platform = Arc::clone(&state.platform);
    let paths = state.paths.clone();
    let cancel = Arc::clone(&state.install_cancel);
    let outcome = blocking(move || {
        steps::install(
            &*platform,
            &paths,
            &patch.package,
            &patch.certificate_sha256,
            &patch.patcher_version,
            &cancel,
            Duration::from_millis(500),
        )
    })
    .await
    .map_err(|e| fail("install", e))?;
    tracing::info!(?outcome, "install");
    if let InstallOutcome::Installed { record } = &outcome {
        state
            .update(|s| s.setup.installed(record.clone()))
            .map_err(|e| fail("save", e))?;
        finish_if_done(&state);
    }
    Ok(outcome)
}

#[tauri::command]
pub fn cancel_install(state: State<'_, App>) {
    state.install_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn request_uninstall(state: State<'_, App>) -> CmdResult<()> {
    state
        .platform
        .request_uninstall(state.settings().setup.game_package())
        .map_err(|e| fail("uninstall", e))
}

/// Whether this app may install apps. True off Android, where nothing installs.
#[tauri::command]
pub async fn install_permission(state: State<'_, App>) -> CmdResult<bool> {
    if !state.platform.is_android() {
        return Ok(true);
    }
    state
        .platform
        .can_install_packages()
        .map_err(|e| fail("install permission", e))
}

#[tauri::command]
pub async fn open_install_permission(state: State<'_, App>) -> CmdResult<()> {
    state
        .platform
        .open_install_permission_settings()
        .map_err(|e| fail("install permission", e))
}

/// Open a web link in the browser. Only `https://` links are opened.
#[tauri::command]
pub async fn open_url(state: State<'_, App>, url: String) -> CmdResult<()> {
    if !url.starts_with("https://") {
        return Err(fail("open link", anyhow!("only https links can be opened")));
    }
    state.platform.open_url(&url).map_err(|e| fail("open link", e))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    status: GameStatus,
    version_name: Option<String>,
    /// The keystore's certificate, once one exists.
    certificate: Option<String>,
}

#[tauri::command]
pub async fn game_status(state: State<'_, App>) -> CmdResult<GameView> {
    let paths = state.paths.clone();
    let certificate = blocking(move || crate::signing::certificate(&paths))
        .await
        .map_err(|e| fail("signing certificate", e))?;
    let info = state
        .platform
        .package_info(state.settings().setup.game_package())
        .map_err(|e| fail("game status", e))?;
    let status = crate::setup::classify_game(info.installed, &info.certificates, certificate.as_deref());
    Ok(GameView {
        status,
        version_name: info.version_name,
        certificate,
    })
}

#[tauri::command]
pub async fn server_start(state: State<'_, App>, notification: NotificationText) -> CmdResult<()> {
    if start_server(&state, notification).await? {
        launch_game(state).await?;
    }
    Ok(())
}

async fn start_server(state: &App, notification: NotificationText) -> CmdResult<bool> {
    let _busy = state.begin("Start server").map_err(|e| fail("start", e))?;
    let settings = state.settings();
    let patched_key = settings.setup.patch.as_ref().map(|p| p.server_key.clone());
    state
        .server
        .start(&state.paths, &settings, patched_key.as_deref(), notification, state.idle_limit())
        .await?;
    Ok(settings.server.launch_game)
}

#[tauri::command]
pub async fn launch_game(state: State<'_, App>) -> CmdResult<()> {
    let settings = state.settings();
    let package = settings.setup.game_package();
    // Off Android `launch_app` explains itself.
    if state.platform.is_android() && !state.platform.package_info(package).map_err(|e| fail("open game", e))?.installed {
        return Err(fail("open game", anyhow!(Message::GameNotInstalled)));
    }
    state
        .platform
        .launch_app(package)
        .map_err(|e| fail("open game", e))
}

#[tauri::command]
pub async fn server_stop(state: State<'_, App>) -> CmdResult<()> {
    state.server.stop(None).await.map_err(|e| fail("stop", e))
}

#[tauri::command]
pub fn server_status(state: State<'_, App>) -> ServerStatus {
    state.server.status()
}

#[tauri::command]
pub fn get_settings(state: State<'_, App>) -> ServerSettings {
    state.settings().server
}

fn validate_settings_update(old: &ServerSettings, new: &ServerSettings) -> Result<()> {
    anyhow::ensure!(old.storage == new.storage, "Use storage migration to change the save backend");
    new.validate()
}

#[tauri::command]
pub fn update_settings(state: State<'_, App>, server: ServerSettings) -> CmdResult<ServerSettings> {
    let _busy = state.begin("Settings").map_err(|e| fail("settings", e))?;
    validate_settings_update(&state.settings().server, &server).map_err(|e| fail("settings", e))?;
    let level = server.log_level;
    state
        .update(|s| s.server = server.clone())
        .map_err(|e| fail("settings", e))?;
    state.log_control.set_level(level);
    tracing::info!(?server, "settings saved");
    Ok(server)
}

/// Save telemetry independently of unsaved server form edits.
#[tauri::command]
pub fn set_telemetry(state: State<'_, App>, enabled: bool) -> CmdResult<()> {
    let _busy = state.begin("Settings").map_err(|e| fail("settings", e))?;
    state
        .update(|s| s.server.no_telemetry = !enabled)
        .map_err(|e| fail("settings", e))
}

/// Whether the app looks for updates when it starts.
#[tauri::command]
pub fn get_update_check(state: State<'_, App>) -> bool {
    state.settings().updates.check
}

#[tauri::command]
pub fn set_update_check(state: State<'_, App>, enabled: bool) -> CmdResult<()> {
    let _busy = state.begin("Settings").map_err(|e| fail("settings", e))?;
    state
        .update(|s| s.updates.check = enabled)
        .map_err(|e| fail("settings", e))?;
    tracing::info!(enabled, "update checks");
    if !enabled { state.update_cancel.store(true, Ordering::SeqCst); }
    Ok(())
}

#[tauri::command]
pub fn get_auto_download(state: State<'_, App>) -> bool {
    state.settings_error.is_none() && state.settings().updates.auto_download
}

#[tauri::command]
pub fn set_auto_download(state: State<'_, App>, enabled: bool) -> CmdResult<()> {
    state.update(|s| s.updates.auto_download = enabled).map_err(|e| fail("settings", e))?;
    if !enabled { state.update_cancel.store(true, Ordering::SeqCst); }
    Ok(())
}

#[tauri::command]
pub async fn update_ready(state: State<'_, App>) -> CmdResult<bool> {
    let _guard = update::claim_update(&state.update_busy).ok_or_else(|| fail("update", anyhow!(Message::Busy)))?;
    let apk = state.update.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|r| r.apk.clone());
    let paths = state.paths.clone();
    blocking(move || Ok(apk.as_ref().is_some_and(|apk| update::ready(&paths, apk))))
        .await.map_err(|e| fail("update", e))
}

#[tauri::command]
pub async fn download_update<R: Runtime>(app: AppHandle<R>, state: State<'_, App>) -> CmdResult<bool> {
    if !state.platform.is_android() || state.settings_error.is_some() || !state.settings().updates.check || !state.settings().updates.auto_download {
        return Ok(false);
    }
    let _guard = update::claim_update(&state.update_busy).ok_or_else(|| fail("update", anyhow!(Message::Busy)))?;
    let apk = state.update.lock().unwrap_or_else(|e| e.into_inner()).as_ref().and_then(|r| r.apk.clone())
        .ok_or_else(|| fail("update", anyhow!(Message::NoUpdate)))?;
    let paths = state.paths.clone();
    let cancel = Arc::clone(&state.update_cancel);
    cancel.store(false, Ordering::SeqCst);
    let sink = progress_sink(&app);
    blocking(move || update::download(&paths, &apk, &cancel, &mut Forward::new("update", sink)))
        .await.map_err(|e| fail("download update", e))
}

#[tauri::command]
pub fn cancel_update_download(state: State<'_, App>) {
    state.update_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
pub async fn server_release_notes() -> CmdResult<String> {
    blocking(update::server_release_notes).await.map_err(|e| fail("server release notes", e))
}

/// Look for a newer release. An `automatic` check does nothing when the user
/// turned checks off, or when that setting could not be loaded.
#[tauri::command]
pub async fn check_update(state: State<'_, App>, automatic: bool) -> CmdResult<Option<Release>> {
    if automatic && (state.settings_error.is_some() || !state.settings().updates.check) {
        return Ok(None);
    }
    let platform = Arc::clone(&state.platform);
    let found = blocking(move || {
        let source = platform.installed_apk().unwrap_or_else(|error| {
            tracing::warn!(%error, "could not locate installed APK; using full updates");
            None
        });
        update::check(source.as_deref())
    }).await.map_err(|e| fail("update check", e))?;
    match &found {
        Some(release) => tracing::info!(version = %release.version, "an update is available"),
        None => tracing::info!("hd-mobile is up to date"),
    }
    match state.update.lock() {
        Ok(mut update) => update.clone_from(&found),
        Err(poisoned) => poisoned.into_inner().clone_from(&found),
    }
    Ok(found)
}

/// Download the release found by [`check_update`] and hand it to Android's
/// installer, which closes this app to replace it.
#[tauri::command]
pub async fn install_update<R: Runtime>(app: AppHandle<R>, state: State<'_, App>) -> CmdResult<UpdateOutcome> {
    let _guard = update::claim_update(&state.update_busy).ok_or_else(|| fail("update", anyhow!(Message::Busy)))?;
    let _busy = state.begin("Update").map_err(|e| fail("update", e))?;
    let apk = match state.update.lock() {
        Ok(update) => update.clone(),
        Err(poisoned) => poisoned.into_inner().clone(),
    }
    .and_then(|release| release.apk)
    .ok_or_else(|| fail("update", anyhow!(Message::NoUpdate)))?;
    let server_stopped = async || {
        if state.server.is_running().await {
            return Err(fail("update", anyhow!(Message::StopServerForUpdate)));
        }
        Ok(())
    };
    server_stopped().await?;
    // Asked before the download, so it is not wasted.
    if !state.platform.can_install_packages().map_err(|e| fail("install permission", e))? {
        return Ok(UpdateOutcome::NeedsPermission);
    }
    let cancel = Arc::clone(&state.install_cancel);
    cancel.store(false, Ordering::SeqCst);

    let paths = state.paths.clone();
    let sink = progress_sink(&app);
    let download_cancel = Arc::clone(&cancel);
    let downloaded = blocking(move || {
        update::download(&paths, &apk, &download_cancel, &mut Forward::new("update", sink))
    })
    .await
    .map_err(|e| fail("download update", e))?;
    if !downloaded {
        return Ok(UpdateOutcome::Cancelled);
    }
    // It may have been started during the download.
    server_stopped().await?;

    let platform = Arc::clone(&state.platform);
    let file = state.paths.update_apk();
    let end = blocking(move || steps::run_session(&*platform, &file, &cancel, Duration::from_millis(500)))
        .await
        .map_err(|e| fail("install update", e))?;
    tracing::info!(?end, "update");
    Ok(match end {
        SessionEnd::Installed => UpdateOutcome::Installed,
        SessionEnd::Cancelled => UpdateOutcome::Cancelled,
        SessionEnd::Failed(message) => UpdateOutcome::Failed {
            error: Failure {
                message: Some(Message::UpdateInstallFailed),
                detail: Some(message),
            },
        },
    })
}

/// The game files the editor can open.
#[tauri::command]
pub async fn list_assets(state: State<'_, App>) -> CmdResult<Vec<AssetFile>> {
    let paths = state.paths.clone();
    blocking(move || assets::list(&paths))
        .await
        .map_err(|e| fail("list game files", e))
}

#[tauri::command]
pub async fn read_asset(state: State<'_, App>, name: String) -> CmdResult<AssetText> {
    let paths = state.paths.clone();
    blocking(move || assets::read(&paths, &name))
        .await
        .map_err(|e| fail("open game file", e))
}

/// Save an edited game file. Returns whether it differs from the original.
#[tauri::command]
pub async fn save_asset(state: State<'_, App>, name: String, text: String) -> CmdResult<bool> {
    let paths = state.paths.clone();
    blocking(move || {
        let edited = assets::save(&paths, &name, &text)?;
        tracing::info!(%name, edited, "game file saved");
        Ok(edited)
    })
    .await
    .map_err(|e| fail("save game file", e))
}

/// Drop the edit of a game file. Returns the original.
#[tauri::command]
pub async fn revert_asset(state: State<'_, App>, name: String) -> CmdResult<AssetText> {
    let paths = state.paths.clone();
    blocking(move || {
        assets::revert(&paths, &name)?;
        tracing::info!(%name, "game file reverted");
        assets::read(&paths, &name)
    })
    .await
    .map_err(|e| fail("revert game file", e))
}

#[tauri::command]
pub fn logs_since(state: State<'_, App>, from: u64) -> Vec<LogLine> {
    state.logs.since(from)
}

/// Ask where to save and write `data` there. False when the user cancelled.
async fn save_as<R: Runtime>(app: &AppHandle<R>, name: String, filter: (&'static str, &'static [&'static str]), data: Vec<u8>) -> Result<bool> {
    let dialog_app = app.clone();
    let target = blocking(move || {
        Ok(dialog_app
            .dialog()
            .file()
            .set_file_name(name)
            .add_filter(filter.0, filter.1)
            .blocking_save_file())
    })
    .await?;
    let Some(target) = target else {
        return Ok(false);
    };
    let fs_app = app.clone();
    blocking(move || {
        let mut options = OpenOptions::new();
        options.read(false).write(true).create(true).truncate(true);
        let mut file = fs_app.fs().open(target, options).context("opening the destination")?;
        file.write_all(&data).context("writing the file")?;
        file.sync_all().ok();
        Ok(true)
    })
    .await
}

fn date_stamp() -> String {
    // Days since the epoch to a civil date (UTC), without a date library.
    let days = (crate::logging::now_millis() / 86_400_000) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[tauri::command]
pub async fn export_logs<R: Runtime>(app: AppHandle<R>, state: State<'_, App>) -> CmdResult<bool> {
    let mut text = format!("hd-mobile {} log, saved {} (times UTC)\n", env!("CARGO_PKG_VERSION"), date_stamp());
    for line in state.logs.since(0) {
        text.push_str(&line.to_text());
        text.push('\n');
    }
    save_as(&app, format!("hd-mobile-log-{}.txt", date_stamp()), ("Text", &["txt"]), text.into_bytes())
        .await
        .map_err(|e| fail("export log", e))
}

#[tauri::command]
pub async fn backup_export<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, App>,
    passphrase: Option<String>,
) -> CmdResult<Option<backup::Contents>> {
    let _busy = state.begin("Backup").map_err(|e| fail("backup", e))?;
    // A copy of saves in use could be torn, and reading an open SQLite
    // database from this process would drop the server's file lock.
    if state.server.is_running().await {
        return Err(fail("backup", anyhow!(Message::StopServerForExport)));
    }
    let paths = state.paths.clone();
    let settings = state.settings();
    let encrypted = passphrase.is_some();
    let (data, contents) = blocking(move || backup::export(&paths, &settings, passphrase.as_deref()))
        .await
        .map_err(|e| fail("backup", e))?;
    let name = if encrypted {
        format!("hd-mobile-backup-{}.zip.age", date_stamp())
    } else {
        format!("hd-mobile-backup-{}.zip", date_stamp())
    };
    let filter: (&'static str, &'static [&'static str]) = if encrypted {
        ("Encrypted backup", &["age"])
    } else {
        ("Backup", &["zip"])
    };
    let saved = save_as(&app, name, filter, data)
        .await
        .map_err(|e| fail("backup", e))?;
    if saved {
        tracing::info!(encrypted, ?contents, "backup exported");
    }
    Ok(saved.then_some(contents))
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BackupPick {
    Cancelled,
    Picked { encrypted: bool },
}

#[tauri::command]
pub async fn backup_pick<R: Runtime>(app: AppHandle<R>, state: State<'_, App>) -> CmdResult<BackupPick> {
    let _busy = state.begin("Restore").map_err(|e| fail("restore", e))?;
    let dialog_app = app.clone();
    let picked = blocking(move || Ok(dialog_app.dialog().file().blocking_pick_file()))
        .await
        .map_err(|e| fail("file picker", e))?;
    let Some(picked) = picked else {
        return Ok(BackupPick::Cancelled);
    };
    let paths = state.paths.clone();
    let fs_app = app.clone();
    let encrypted = blocking(move || {
        let mut options = OpenOptions::new();
        options.read(true);
        let file = fs_app.fs().open(picked, options).context("opening the backup")?;
        backup::stage_import(file, &paths)
    })
    .await
    .map_err(|e| fail("restore", e))?;
    Ok(BackupPick::Picked { encrypted })
}

#[tauri::command]
pub async fn backup_import(state: State<'_, App>, passphrase: Option<String>) -> CmdResult<backup::Contents> {
    let _busy = state.begin("Restore").map_err(|e| fail("restore", e))?;
    if state.server.is_running().await {
        return Err(fail("restore", anyhow!(Message::StopServerForRestore)));
    }
    if let Some(error) = &state.settings_error { return Err(fail("restore", anyhow!("current settings are unreadable: {error}"))); }
    let paths = state.paths.clone();
    let current = state.settings();
    let (settings, contents) = blocking(move || {
        let data = std::fs::read(paths.pending_import()).context(Message::BackupGone)?;
        let restore = backup::read(&data, passphrase.as_deref())?;
        let contents = restore.contents.clone();
        crate::snapshot::create(&paths, &current, "preRestore").context("creating pre-restore snapshot")?;
        let settings = restore.apply(&paths)?;
        let _ = std::fs::remove_file(paths.pending_import());
        Ok((settings, contents))
    })
    .await
    .map_err(|e| fail("restore", e))?;
    state.replace_settings(settings);
    tracing::info!(?contents, "backup restored");
    Ok(contents)
}

#[tauri::command]
pub fn backup_discard(state: State<'_, App>) {
    let _ = std::fs::remove_file(state.paths.pending_import());
}

/// Configuration is independent of the server-settings form.
#[tauri::command]
pub fn snapshot_settings(state: State<'_, App>) -> crate::settings::SnapshotSettings { state.settings().snapshots }

#[tauri::command]
pub fn set_snapshot_settings(state: State<'_, App>, settings: crate::settings::SnapshotSettings) -> CmdResult<crate::settings::SnapshotSettings> {
    let _busy = state.begin("Settings").map_err(|e| fail("settings", e))?;
    settings.validate().map_err(|e| fail("snapshot settings", e))?;
    state.update(|s| s.snapshots = settings.clone()).map_err(|e| fail("snapshot settings", e))?;
    Ok(settings)
}

#[tauri::command]
pub fn snapshot_status(state: State<'_, App>) -> crate::server::SnapshotStatus { state.server.snapshot_status() }

#[tauri::command]
pub async fn snapshot_latest(state: State<'_, App>) -> CmdResult<Option<crate::snapshot::SnapshotInfo>> {
    let paths = state.paths.clone();
    blocking(move || crate::snapshot::latest(&paths)).await.map_err(|e| fail("snapshots", e))
}

#[tauri::command]
pub async fn snapshot_list(state: State<'_, App>) -> CmdResult<Vec<crate::snapshot::SnapshotInfo>> {
    let _busy = state.begin("Snapshots").map_err(|e| fail("snapshots", e))?;
    // Wait for a stop's snapshot to complete before reading its directory.
    if state.server.is_running().await { return Err(fail("snapshots", anyhow!(Message::StopServerForExport))); }
    let paths = state.paths.clone();
    blocking(move || crate::snapshot::list(&paths)).await.map_err(|e| fail("snapshots", e))
}

#[tauri::command]
pub async fn snapshot_create(state: State<'_, App>) -> CmdResult<crate::snapshot::SnapshotInfo> {
    let _busy = state.begin("Snapshot").map_err(|e| fail("snapshot", e))?;
    if state.server.is_running().await { return Err(fail("snapshot", anyhow!(Message::StopServerForExport))); }
    if let Some(error) = &state.settings_error { return Err(fail("snapshot", anyhow!("current settings are unreadable: {error}"))); }
    let paths = state.paths.clone(); let settings = state.settings();
    blocking(move || crate::snapshot::create(&paths, &settings, "manual")).await.map_err(|e| fail("snapshot", e))
}

#[tauri::command]
pub async fn snapshot_delete(state: State<'_, App>, id: String) -> CmdResult<()> {
    let _busy = state.begin("Snapshot").map_err(|e| fail("snapshot", e))?;
    if state.server.is_running().await { return Err(fail("snapshots", anyhow!(Message::StopServerForExport))); }
    crate::snapshot::delete(&state.paths, &id).map_err(|e| fail("snapshot", e))
}

#[tauri::command]
pub async fn snapshot_restore(state: State<'_, App>, id: String) -> CmdResult<backup::Contents> {
    let _busy = state.begin("Restore").map_err(|e| fail("restore", e))?;
    if state.server.is_running().await { return Err(fail("restore", anyhow!(Message::StopServerForRestore))); }
    if let Some(error) = &state.settings_error { return Err(fail("restore", anyhow!("current settings are unreadable: {error}"))); }
    let paths = state.paths.clone(); let current = state.settings();
    let (settings, contents) = blocking(move || {
        let restore = crate::snapshot::read(&paths, &id)?;
        let contents = restore.contents.clone();
        crate::snapshot::create_protected(&paths, &current, "preRestore", Some(&id)).context("creating pre-restore snapshot")?;
        Ok((restore.apply(&paths)?, contents))
    }).await.map_err(|e| fail("restore", e))?;
    state.replace_settings(settings);
    Ok(contents)
}

#[tauri::command]
pub async fn farm_list(state: State<'_, App>) -> CmdResult<crate::farms::FarmState> {
    let _busy = state.begin("Farms").map_err(|e| fail("farms", e))?;
    let settings = state.settings();
    if state.server.is_running().await {
        let cached = state.farm_cache.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some(cached) = cached.filter(|c| c.selected == settings.farms.selected && c.storage == settings.server.storage) { return Ok(cached); }
        return Ok(crate::farms::FarmState { selected: settings.farms.selected, farms: Vec::new(), storage: settings.server.storage });
    }
    let paths = state.paths.clone();
    let result = blocking(move || crate::farms::list(&paths, &settings)).await.map_err(|e| fail("farms", e))?;
    *state.farm_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(result.clone());
    Ok(result)
}

async fn farm_change(state: &App, change: impl FnOnce(&crate::paths::Paths, &mut crate::settings::Settings) -> Result<crate::farms::FarmState> + Send + 'static) -> CmdResult<crate::farms::FarmState> {
    let _busy = state.begin("Farms").map_err(|e| fail("farms", e))?;
    if state.server.is_running().await { return Err(fail("farms", anyhow!(Message::StopServerForExport))); }
    if let Some(error) = &state.settings_error { return Err(fail("farms", anyhow!("current settings are unreadable: {error}"))); }
    let paths = state.paths.clone();
    let mut settings = state.settings();
    let (result, profiles) = blocking(move || {
        let result = change(&paths, &mut settings)?;
        Ok((result, settings.farms))
    }).await.map_err(|e| fail("farms", e))?;
    state.update(|s| s.farms = profiles).map_err(|e| fail("farms", e))?;
    *state.farm_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(result.clone());
    Ok(result)
}

#[tauri::command]
pub async fn farm_create(state: State<'_, App>, label: String) -> CmdResult<crate::farms::FarmState> {
    farm_change(&state, move |p, s| crate::farms::create(p, s, label)).await
}
#[tauri::command]
pub async fn farm_duplicate(state: State<'_, App>, id: String, label: String) -> CmdResult<crate::farms::FarmState> {
    farm_change(&state, move |p, s| crate::farms::duplicate(p, s, &id, label)).await
}
#[tauri::command]
pub async fn farm_rename(state: State<'_, App>, id: String, label: String) -> CmdResult<crate::farms::FarmState> {
    farm_change(&state, move |p, s| crate::farms::rename(p, s, &id, label)).await
}
#[tauri::command]
pub async fn farm_select(state: State<'_, App>, id: String) -> CmdResult<crate::farms::FarmState> {
    farm_change(&state, move |p, s| crate::farms::select(p, s, &id)).await
}
#[tauri::command]
pub async fn farm_archive(state: State<'_, App>, id: String, archived: bool) -> CmdResult<crate::farms::FarmState> {
    farm_change(&state, move |p, s| crate::farms::archive(p, s, &id, archived)).await
}

#[tauri::command]
pub async fn storage_migrate(state: State<'_, App>, target: crate::settings::Storage) -> CmdResult<crate::farms::FarmState> {
    migrate_app(&state, target).await
}

async fn migrate_app(state: &App, target: crate::settings::Storage) -> CmdResult<crate::farms::FarmState> {
    let _busy = state.begin("Storage migration").map_err(|e| fail("storage migration", e))?;
    if state.server.is_running().await { return Err(fail("storage migration", anyhow!(Message::StopServerForExport))); }
    if let Some(error) = &state.settings_error { return Err(fail("storage migration", anyhow!("current settings are unreadable: {error}"))); }
    let paths = state.paths.clone();
    let mut settings = state.settings();
    let (result, updated) = blocking(move || {
        let result = crate::migration::migrate(&paths, &mut settings, target);
        Ok((result, settings))
    }).await.map_err(|e| fail("storage migration", e))?;
    state.replace_settings(updated);
    let result = result.map_err(|e| fail("storage migration", e))?;
    *state.farm_cache.lock().unwrap_or_else(|e| e.into_inner()) = Some(result.clone());
    Ok(result)
}

#[tauri::command]
pub async fn storage_breakdown(state: State<'_, App>) -> CmdResult<crate::storage::StorageBreakdown> {
    let _busy = state.begin("Storage").map_err(|e| fail("storage", e))?;
    let _ = state.server.is_running().await;
    let paths = state.paths.clone();
    blocking(move || crate::storage::breakdown(&paths)).await.map_err(|e| fail("storage", e))
}

#[tauri::command]
pub async fn storage_clear_captures(state: State<'_, App>) -> CmdResult<u64> {
    let _busy = state.begin("Clear captures").map_err(|e| fail("clear captures", e))?;
    if state.server.is_running().await {
        return Err(fail("clear captures", anyhow!(Message::StopServerForExport)));
    }
    let paths = state.paths.clone();
    blocking(move || crate::storage::clear_captures(&paths)).await.map_err(|e| fail("clear captures", e))
}

#[tauri::command]
pub async fn storage_cleanup<R: Runtime>(app: AppHandle<R>, state: State<'_, App>) -> CmdResult<u64> {
    let _guard = update::claim_update(&state.update_busy).ok_or_else(|| fail("storage", anyhow!(Message::Busy)))?;
    let _busy = state.begin("Storage cleanup").map_err(|e| fail("storage", e))?;
    let paths = state.paths.clone();
    let result = blocking(move || crate::storage::cleanup(&paths)).await.map_err(|e| fail("storage cleanup", e));
    let _ = app.emit("update-cleaned", ());
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn farm_change_persists_selection_and_rejects_bad_mutation() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::paths::Paths::new(dir.path().join("files"), dir.path().join("cache"));
        std::fs::create_dir_all(paths.server_dir()).unwrap();
        std::os::unix::fs::symlink(concat!(env!("CARGO_MANIFEST_DIR"), "/../../hd-server/resources"), paths.resources_dir()).unwrap();
        let (logs, control) = crate::logging::init(Default::default());
        let app = App::new(paths.clone(), Arc::new(crate::platform::Desktop), logs, control);
        let first = farm_change(&app, |p, s| crate::farms::create(p, s, "Boundary".into())).await.unwrap();
        assert_eq!(crate::settings::Settings::load(&paths.settings()).unwrap().farms.selected, first.selected);
        let previous = app.settings();
        assert!(farm_change(&app, |p, s| crate::farms::archive(p, s, &s.farms.selected.clone(), true)).await.is_err());
        assert_eq!(app.settings(), previous);
        assert_eq!(crate::settings::Settings::load(&paths.settings()).unwrap(), previous);
        app.update(|s| s.snapshots.max_bytes = 1).unwrap();
        assert!(migrate_app(&app, crate::settings::Storage::Sqlite).await.is_err());
        assert_eq!(app.settings().server.storage, crate::settings::Storage::File);
        app.update(|s| s.snapshots.max_bytes = 256 * 1024 * 1024).unwrap();
        let sqlite = migrate_app(&app, crate::settings::Storage::Sqlite).await.unwrap();
        assert_eq!(sqlite.selected, first.selected);
        let file = migrate_app(&app, crate::settings::Storage::File).await.unwrap();
        assert_eq!(file.selected, first.selected);
        assert_eq!(crate::settings::Settings::load(&paths.settings()).unwrap(), app.settings());
    }

    #[test]
    fn settings_form_rejects_backend_switch() {
        let old = ServerSettings::default();
        let mut next = old.clone();
        next.storage = crate::settings::Storage::Sqlite;
        assert!(validate_settings_update(&old, &next).is_err());
        assert!(validate_settings_update(&old, &old).is_ok());
    }

    #[tokio::test]
    async fn start_is_busy_during_backup_and_restore() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::paths::Paths::new(dir.path(), dir.path().join("cache"));
        let (logs, control) = crate::logging::init(Default::default());
        let app = App::new(paths, Arc::new(crate::platform::Desktop), logs, control);
        for task in ["Backup", "Restore", "Snapshot", "Snapshots", "Storage cleanup"] {
            let _guard = app.begin(task).unwrap();
            let error = start_server(&app, NotificationText::default()).await.unwrap_err();
            assert_eq!(error.message, Some(Message::Busy));
        }
    }
}
