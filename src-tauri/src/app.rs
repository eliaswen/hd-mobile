//! Shared app state: paths, settings, the device, the server and the log.

use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Result, anyhow, bail};

use crate::logging::{LogBuffer, LogControl};
use crate::message::Message;
use crate::paths::Paths;
use crate::platform::Platform;
use crate::server::{IdleLimit, ServerManager};
use crate::settings::Settings;
use crate::setup::Files;
use crate::update::Release;

pub struct App {
    pub paths: Paths,
    pub platform: Arc<dyn Platform>,
    pub settings: Arc<Mutex<Settings>>,
    /// Why settings.json could not be loaded. While set, nothing is saved,
    /// so a file from a newer app version is never overwritten.
    pub settings_error: Option<String>,
    pub server: Arc<ServerManager>,
    pub logs: Arc<LogBuffer>,
    pub log_control: LogControl,
    /// The setup task running now, if any.
    busy: Mutex<Option<&'static str>>,
    /// Stops the running install, or the download of an update.
    pub install_cancel: Arc<AtomicBool>,
    /// The newer release found by the last update check.
    pub update: Mutex<Option<Release>>,
    pub update_busy: AtomicBool,
    pub update_cancel: Arc<AtomicBool>,
    pub farm_cache: Mutex<Option<crate::farms::FarmState>>,
}

/// Releases the busy flag when dropped.
pub struct BusyGuard<'a>(&'a Mutex<Option<&'static str>>);

impl Drop for BusyGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut busy) = self.0.lock() {
            *busy = None;
        }
    }
}

impl App {
    pub fn new(paths: Paths, platform: Arc<dyn Platform>, logs: Arc<LogBuffer>, log_control: LogControl) -> Self {
        let (settings, settings_error) = match Settings::load(&paths.settings()) {
            Ok(settings) => (settings, None),
            Err(error) => {
                tracing::error!(error = format!("{error:#}"), "settings.json could not be loaded");
                (Settings::default(), Some(format!("{error:#}")))
            }
        };
        log_control.set_level(settings.server.log_level);
        let settings = Arc::new(Mutex::new(settings));
        let snapshot_settings = Arc::clone(&settings);
        let snapshot_paths = paths.clone();
        let readable = settings_error.is_none();
        let hook = Arc::new(move || {
            if !readable { anyhow::bail!("settings could not be loaded; automatic snapshot skipped"); }
            let settings = snapshot_settings.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if !settings.snapshots.enabled { return Ok(None); }
            crate::snapshot::create(&snapshot_paths, &settings, "stop").map(Some)
        });
        Self {
            paths,
            server: ServerManager::with_snapshot_hook(Arc::clone(&platform), Some(hook)),
            platform,
            settings,
            settings_error,
            logs,
            log_control,
            busy: Mutex::new(None),
            install_cancel: Arc::new(AtomicBool::new(false)),
            update: Mutex::new(None),
            update_busy: AtomicBool::new(false),
            update_cancel: Arc::new(AtomicBool::new(false)),
            farm_cache: Mutex::new(None),
        }
    }

    pub fn settings(&self) -> Settings {
        match self.settings.lock() {
            Ok(settings) => settings.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Change the settings and save them.
    pub fn update<T>(&self, change: impl FnOnce(&mut Settings) -> T) -> Result<T> {
        if let Some(error) = &self.settings_error {
            return Err(anyhow!("{error}").context(Message::SettingsReadOnly));
        }
        let mut settings = match self.settings.lock() {
            Ok(settings) => settings,
            Err(poisoned) => poisoned.into_inner(),
        };
        let mut next = settings.clone();
        let result = change(&mut next);
        next.save(&self.paths.settings())?;
        *settings = next;
        Ok(result)
    }

    /// Replace all settings (backup import).
    pub fn replace_settings(&self, new: Settings) {
        self.log_control.set_level(new.server.log_level);
        *self.farm_cache.lock().unwrap_or_else(|e| e.into_inner()) = None;
        match self.settings.lock() {
            Ok(mut settings) => *settings = new,
            Err(poisoned) => *poisoned.into_inner() = new,
        }
    }

    pub fn files(&self) -> Files {
        Files {
            picked_apk: self.paths.picked_apk().is_file(),
            patched_apk: self.paths.patched_apk().is_file(),
            resources: self.paths.resources_dir().is_dir(),
            client_assets: crate::assets::available(&self.paths),
        }
    }

    /// Claim the single setup slot, so two steps never run at once.
    pub fn begin(&self, task: &'static str) -> Result<BusyGuard<'_>> {
        let mut busy = match self.busy.lock() {
            Ok(busy) => busy,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(running) = *busy {
            tracing::warn!(running, task, "another task is running");
            bail!(Message::Busy);
        }
        if self.paths.files.join("migration-journal.json").try_exists()? {
            bail!("An interrupted save migration requires an app restart for recovery");
        }
        *busy = Some(task);
        Ok(BusyGuard(&self.busy))
    }

    pub fn idle_limit(&self) -> IdleLimit {
        let settings = Arc::clone(&self.settings);
        Arc::new(move || {
            let minutes = settings.lock().ok()?.server.idle_stop_minutes?;
            Some(Duration::from_secs(u64::from(minutes) * 60))
        })
    }

    /// Delete the patched APK once it is installed.
    pub fn remove_patched_apk(&self) {
        let path = self.paths.patched_apk();
        match std::fs::remove_file(&path) {
            Ok(()) => tracing::info!(path = %path.display(), "removed the patched APK"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::warn!(path = %path.display(), error = %e, "could not remove the patched APK"),
        }
    }
}
