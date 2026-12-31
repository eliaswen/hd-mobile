//! The work behind each wizard step. These are blocking functions: callers
//! run them in `spawn_blocking` and forward [`ProgressEvent`]s to the UI.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::logging::now_millis;
use crate::message::{Failure, Message};
use crate::paths::Paths;
use crate::platform::Platform;
use crate::setup::{
    ApkVerdict, BOOTSTRAP_URL, Build, GAME_HOST, GAME_LABEL, GAME_PACKAGE, GAME_PORT, GameStatus, InstallRecord,
    PatchRecord, PickedApk, ResourcesRecord, classify_apk, classify_game,
};

pub const PATCHER_VERSION: &str = env!("HD_PATCHER_VERSION");
pub const DUMPER_VERSION: &str = env!("HD_DUMPER_VERSION");
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const BUILD: Build = Build { app: APP_VERSION, dumper: DUMPER_VERSION, patcher: PATCHER_VERSION };
pub const SERVER_VERSION: &str = env!("HD_SERVER_VERSION");

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Progress {
    Step { index: usize, total: usize, title: String },
    /// One of the app's own messages, which the UI translates.
    Report { message: Message },
    /// A line from hd-patcher or hd-dumper, in English.
    Message { text: String },
    Entry { done: usize, total: usize, name: String },
    Done { text: String, millis: u64 },
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    /// `copy`, `resources`, `patch`, `install` or `update`.
    pub task: &'static str,
    #[serde(flatten)]
    pub progress: Progress,
}

pub type Sink = Arc<dyn Fn(ProgressEvent) + Send + Sync>;

/// Forwards both crates' progress callbacks to a [`Sink`], with per-entry
/// updates throttled so the UI is not flooded.
pub struct Forward {
    task: &'static str,
    sink: Sink,
    last_entry: Option<Instant>,
}

impl Forward {
    pub fn new(task: &'static str, sink: Sink) -> Self {
        Self {
            task,
            sink,
            last_entry: None,
        }
    }

    fn send(&self, progress: Progress) {
        (self.sink)(ProgressEvent {
            task: self.task,
            progress,
        })
    }

    pub fn report(&self, message: Message) {
        tracing::info!(task = self.task, "{message}");
        self.send(Progress::Report { message })
    }

    pub fn message(&self, text: &str) {
        tracing::info!(task = self.task, "{text}");
        self.send(Progress::Message { text: text.into() })
    }

    pub fn entry(&mut self, done: usize, total: usize, name: &str) {
        let now = Instant::now();
        if done < total
            && self
                .last_entry
                .is_some_and(|last| now.duration_since(last) < Duration::from_millis(100))
        {
            return;
        }
        self.last_entry = Some(now);
        self.send(Progress::Entry {
            done,
            total,
            name: name.into(),
        })
    }
}

impl hd_patcher::progress::Progress for Forward {
    fn step(&mut self, index: usize, total: usize, title: &str) {
        tracing::info!(task = self.task, "step {index}/{total}: {title}");
        self.send(Progress::Step {
            index,
            total,
            title: title.into(),
        })
    }
    fn info(&mut self, message: &str) {
        self.message(message)
    }
    fn entry(&mut self, done: usize, total: usize, name: &str) {
        Forward::entry(self, done, total, name)
    }
    fn done(&mut self, message: &str, elapsed: Duration) {
        tracing::info!(task = self.task, "{message}");
        self.send(Progress::Done {
            text: message.into(),
            millis: elapsed.as_millis() as u64,
        })
    }
}

impl hd_dumper::progress::Progress for Forward {
    fn message(&mut self, message: &str) {
        Forward::message(self, message)
    }
    fn entry(&mut self, done: usize, total: usize, name: &str) {
        Forward::entry(self, done, total, name)
    }
}

/// Copy the picked file into the cache, reporting bytes as entries.
pub fn copy_apk(mut source: impl Read, size: Option<u64>, dest: &Path, progress: &mut Forward) -> Result<u64> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = dest.with_extension("partial");
    let result = (|| -> Result<u64> {
        let mut out = std::fs::File::create(&partial).with_context(|| format!("creating {}", partial.display()))?;
        let mut buf = vec![0u8; 1 << 20];
        let mut copied: u64 = 0;
        let total = size.unwrap_or(0) as usize;
        loop {
            let n = source.read(&mut buf).context("reading the picked file")?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n]).context("writing the APK copy")?;
            copied += n as u64;
            progress.entry(copied as usize, total.max(copied as usize), "");
        }
        out.sync_all()?;
        Ok(copied)
    })();
    match result {
        Ok(copied) => {
            std::fs::rename(&partial, dest)?;
            Ok(copied)
        }
        Err(e) => {
            let _ = std::fs::remove_file(&partial);
            Err(e)
        }
    }
}

/// Copy a candidate to a sibling temporary file and publish only after validation.
pub fn pick_apk(source: impl Read, size: Option<u64>, dest: &Path, abis: &[String], progress: &mut Forward) -> Result<(u64, ApkVerdict)> {
    let parent = dest.parent().context("APK destination has no parent")?;
    std::fs::create_dir_all(parent)?;
    let temp = tempfile::NamedTempFile::new_in(parent)?;
    let copied = copy_apk(source, size, temp.path(), progress)?;
    progress.report(Message::CheckingApk);
    let verdict = inspect(temp.path(), abis);
    if matches!(verdict, ApkVerdict::Supported { .. }) {
        temp.persist(dest).map_err(|e| e.error)?;
        #[cfg(unix)] std::fs::File::open(parent)?.sync_all()?;
    }
    Ok((copied, verdict))
}

/// Inspect the copied APK for this device.
pub fn inspect(apk: &Path, device_abis: &[String]) -> ApkVerdict {
    let inspection = hd_patcher::inspect(apk).map_err(|e| format!("{e:#}"));
    if let Err(reason) = &inspection {
        tracing::warn!(%reason, "inspect failed");
    }
    classify_apk(inspection, device_abis)
}

pub fn picked_record(file_name: String, size: u64, verdict: &ApkVerdict) -> Option<PickedApk> {
    match verdict {
        ApkVerdict::Supported { abis } => Some(PickedApk {
            file_name,
            size,
            abis: abis.clone(),
            picked_at: now_millis(),
        }),
        _ => None,
    }
}

/// `dir` with `suffix` added to its name.
fn sibling(dir: &Path, suffix: &str) -> PathBuf {
    let mut name = dir.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    dir.with_file_name(name)
}

fn remove_dir(dir: &Path) -> Result<()> {
    if dir.exists() {
        std::fs::remove_dir_all(dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    Ok(())
}

/// Put the finished `fresh` directory in the place of `target`.
fn swap_in(fresh: &Path, target: &Path) -> Result<()> {
    let old = sibling(target, ".old");
    remove_dir(&old)?;
    if target.exists() {
        std::fs::rename(target, &old).with_context(|| format!("moving {} aside", target.display()))?;
    }
    std::fs::rename(fresh, target).with_context(|| format!("moving {} in", target.display()))?;
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Generate the server's resources from `apk` and dump the game's own files,
/// each into a fresh directory that is then swapped in, so a failed dump keeps
/// the previous ones. The user's edits of the game's files are kept.
pub fn resources(paths: &Paths, apk: &Path, progress: &mut Forward) -> Result<ResourcesRecord> {
    let (target, assets) = (paths.resources_dir(), paths.client_assets_dir());
    let (fresh, fresh_assets) = (sibling(&target, ".new"), sibling(&assets, ".new"));
    remove_dir(&fresh)?;
    remove_dir(&fresh_assets)?;
    let mut options = hd_dumper::Options::new(apk, &fresh);
    options.client_assets = Some(fresh_assets.clone());
    options.require_complete = true;
    // Never look for spec files next to the app or in the working directory.
    options.spec = hd_dumper::Source::Builtin;
    options.shipped = hd_dumper::Source::Builtin;
    let summary = match hd_dumper::dump(&options, progress) {
        Ok(summary) => summary,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&fresh);
            let _ = std::fs::remove_dir_all(&fresh_assets);
            return Err(error.context("generating the resources"));
        }
    };
    for (file, reason) in &summary.skipped {
        tracing::warn!(%file, %reason, "resource not produced");
    }
    swap_in(&fresh_assets, &assets)?;
    swap_in(&fresh, &target)?;
    progress.report(Message::ResourcesWritten {
        resources: summary.files.len(),
        files: summary.client_assets.unwrap_or_default(),
    });
    Ok(ResourcesRecord {
        app_version: APP_VERSION.into(),
        dumper_version: DUMPER_VERSION.into(),
        apk_sha256: summary.apk_sha256,
        files: summary.files.len(),
        at: now_millis(),
    })
}

/// Patch `apk` for the local server into the cache.
pub fn patch(paths: &Paths, apk: &Path, abis: Vec<String>, progress: &mut Forward) -> Result<PatchRecord> {
    let key = hd_server::public_key(&paths.server_key()).context("reading the server key")?;
    let signing = crate::signing::load_or_create(paths)?;
    let options = hd_patcher::Options {
        host: GAME_HOST.into(),
        port: GAME_PORT,
        native: Some(hd_patcher::NativeOptions {
            key,
            allow_local_ranges: true,
            bootstrap_url: Some(BOOTSTRAP_URL.into()),
            keep_login_on_kick: true,
            ..Default::default()
        }),
        identity: Some(hd_patcher::AppIdentity {
            package: GAME_PACKAGE.into(),
            label: GAME_LABEL.into(),
        }),
    };
    let output = paths.patched_apk();
    let report = hd_patcher::patch(apk, &output, &options, &signing, progress).context("patching the APK")?;
    for edit in &report.edits {
        tracing::info!(%edit, "applied");
    }
    Ok(PatchRecord {
        app_version: APP_VERSION.into(),
        patcher_version: PATCHER_VERSION.into(),
        certificate_sha256: report.certificate_sha256,
        server_key: crate::server::hex(&key),
        abis,
        package: GAME_PACKAGE.into(),
        at: now_millis(),
    })
}

/// The status of the game installed as `package`.
pub fn game_status(platform: &dyn Platform, package: &str, own_certificate: Option<&str>) -> Result<GameStatus> {
    let info = platform.package_info(package)?;
    Ok(classify_game(info.installed, &info.certificates, own_certificate))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum InstallOutcome {
    /// A Hay Day signed with another key is installed; it must go first.
    NeedsUninstall { status: GameStatus },
    /// "Install unknown apps" is off for this app.
    NeedsPermission,
    Installed { record: InstallRecord },
    Cancelled,
    Failed { error: Failure },
}

/// How a `PackageInstaller` session ended.
#[derive(Debug, PartialEq, Eq)]
pub enum SessionEnd {
    Installed,
    Cancelled,
    Failed(String),
}

/// Hand `apk` to the system installer and poll the result every `poll` until
/// there is one or `cancel` is set.
pub fn run_session(platform: &dyn Platform, apk: &Path, cancel: &AtomicBool, poll: Duration) -> Result<SessionEnd> {
    let session = platform.begin_install(apk)?;
    tracing::info!(session, "install session committed");
    // The user may take a while on the confirmation screen.
    let deadline = Instant::now() + Duration::from_secs(30 * 60);
    loop {
        if cancel.load(Ordering::SeqCst) {
            tracing::info!(session, "stopped waiting for the installer");
            return Ok(SessionEnd::Cancelled);
        }
        let status = platform.install_status(session)?;
        match status.state.as_str() {
            "pending" => {}
            "success" => return Ok(SessionEnd::Installed),
            "aborted" => return Ok(SessionEnd::Cancelled),
            _ => {
                let message = status.message.unwrap_or_else(|| "unknown error".into());
                tracing::error!(session, %message, "install failed");
                return Ok(SessionEnd::Failed(message));
            }
        }
        if Instant::now() > deadline {
            return Ok(SessionEnd::Cancelled);
        }
        std::thread::sleep(poll);
    }
}

/// Install the patched APK through `PackageInstaller`, polling the result
/// every `poll` until the system reports one or `cancel` is set.
pub fn install(
    platform: &dyn Platform,
    paths: &Paths,
    package: &str,
    own_certificate: &str,
    patcher_version: &str,
    cancel: &AtomicBool,
    poll: Duration,
) -> Result<InstallOutcome> {
    let apk = paths.patched_apk();
    if !apk.is_file() {
        bail!(Message::PatchedApkGone);
    }
    match game_status(platform, package, Some(own_certificate))? {
        status @ (GameStatus::Original | GameStatus::Foreign) => {
            return Ok(InstallOutcome::NeedsUninstall { status });
        }
        GameStatus::Missing | GameStatus::Patched => {}
    }
    if !platform.can_install_packages()? {
        return Ok(InstallOutcome::NeedsPermission);
    }
    cancel.store(false, Ordering::SeqCst);
    match run_session(platform, &apk, cancel, poll)? {
        SessionEnd::Installed => {}
        SessionEnd::Cancelled => return Ok(InstallOutcome::Cancelled),
        SessionEnd::Failed(message) => {
            return Ok(InstallOutcome::Failed {
                error: Failure {
                    message: Some(Message::InstallFailed),
                    detail: Some(message),
                },
            });
        }
    }
    if game_status(platform, package, Some(own_certificate))? != GameStatus::Patched {
        return Ok(InstallOutcome::Failed {
            error: Message::InstalledNotPatched.into(),
        });
    }
    Ok(InstallOutcome::Installed {
        record: InstallRecord {
            patcher_version: patcher_version.into(),
            certificate_sha256: own_certificate.into(),
            at: now_millis(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::mock::Mock;
    use crate::platform::{InstallStatus, PackageInfo};
    use std::sync::Mutex;

    fn paths_with_patched_apk() -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        std::fs::create_dir_all(&paths.cache).unwrap();
        std::fs::write(paths.patched_apk(), b"apk").unwrap();
        (dir, paths)
    }

    fn installed(cert: &str) -> Option<PackageInfo> {
        Some(PackageInfo {
            installed: true,
            version_name: Some("1_43_150".into()),
            version_code: Some(1598),
            certificates: vec![cert.into()],
        })
    }

    fn status(state: &str) -> InstallStatus {
        InstallStatus {
            state: state.into(),
            message: None,
        }
    }

    const POLL: Duration = Duration::from_millis(1);

    #[test]
    fn a_conflicting_game_must_be_uninstalled_first() {
        let (_d, paths) = paths_with_patched_apk();
        let mock = Mock::default();
        *mock.package.lock().unwrap() = installed(crate::setup::ORIGINAL_CERTIFICATE);
        let outcome = install(&mock, &paths, GAME_PACKAGE, "own", "1", &AtomicBool::new(false), POLL).unwrap();
        assert_eq!(
            outcome,
            InstallOutcome::NeedsUninstall {
                status: GameStatus::Original
            }
        );
        assert!(mock.calls().is_empty(), "nothing is uninstalled silently");
    }

    #[test]
    fn the_original_game_may_stay_installed() {
        let (_d, paths) = paths_with_patched_apk();
        let mock = Mock {
            package_name: Some(crate::setup::ORIGINAL_PACKAGE),
            ..Mock::default()
        };
        *mock.package.lock().unwrap() = installed(crate::setup::ORIGINAL_CERTIFICATE);
        let outcome = install(&mock, &paths, GAME_PACKAGE, "own", "1", &AtomicBool::new(false), POLL).unwrap();
        assert_eq!(outcome, InstallOutcome::NeedsPermission);
    }

    #[test]
    fn the_install_permission_is_asked_for() {
        let (_d, paths) = paths_with_patched_apk();
        let mock = Mock::default();
        let outcome = install(&mock, &paths, GAME_PACKAGE, "own", "1", &AtomicBool::new(false), POLL).unwrap();
        assert_eq!(outcome, InstallOutcome::NeedsPermission);
    }

    #[test]
    fn success_is_confirmed_by_the_certificate() {
        let (_d, paths) = paths_with_patched_apk();
        let mock = Mock::default();
        *mock.can_install.lock().unwrap() = true;
        *mock.install_statuses.lock().unwrap() = vec![status("pending"), status("pending"), status("success")];
        // An earlier patched build is installed: a re-patch installs as an
        // update, and afterwards the certificate still matches.
        *mock.package.lock().unwrap() = installed("own");
        let outcome = install(&mock, &paths, GAME_PACKAGE, "own", "0.2.0", &AtomicBool::new(false), POLL).unwrap();
        match outcome {
            InstallOutcome::Installed { record } => assert_eq!(record.patcher_version, "0.2.0"),
            other => panic!("unexpected {other:?}"),
        }
        assert!(mock.calls()[0].starts_with("begin_install"));
    }

    #[test]
    fn success_with_the_wrong_certificate_is_a_failure() {
        let (_d, paths) = paths_with_patched_apk();
        let mock = Mock::default();
        *mock.can_install.lock().unwrap() = true;
        *mock.install_statuses.lock().unwrap() = vec![status("success")];
        let outcome = install(&mock, &paths, GAME_PACKAGE, "own", "1", &AtomicBool::new(false), POLL).unwrap();
        assert!(matches!(outcome, InstallOutcome::Failed { .. }));
    }

    #[test]
    fn user_cancel_and_failure() {
        let (_d, paths) = paths_with_patched_apk();
        let mock = Mock::default();
        *mock.can_install.lock().unwrap() = true;
        *mock.install_statuses.lock().unwrap() = vec![status("aborted")];
        assert_eq!(
            install(&mock, &paths, GAME_PACKAGE, "own", "1", &AtomicBool::new(false), POLL).unwrap(),
            InstallOutcome::Cancelled
        );
        *mock.install_statuses.lock().unwrap() = vec![InstallStatus {
            state: "failure".into(),
            message: Some("INSTALL_FAILED_UPDATE_INCOMPATIBLE".into()),
        }];
        let outcome = install(&mock, &paths, GAME_PACKAGE, "own", "1", &AtomicBool::new(false), POLL).unwrap();
        assert!(matches!(outcome, InstallOutcome::Failed { error } if error.detail.as_ref().is_some_and(|d| d.contains("INCOMPATIBLE"))));
    }

    #[test]
    fn waiting_can_be_cancelled() {
        let (_d, paths) = paths_with_patched_apk();
        let mock = Mock::default();
        *mock.can_install.lock().unwrap() = true;
        *mock.install_statuses.lock().unwrap() = vec![status("pending")];
        let cancel = Arc::new(AtomicBool::new(false));
        let setter = Arc::clone(&cancel);
        let handle = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            setter.store(true, Ordering::SeqCst);
        });
        let outcome = install(&mock, &paths, GAME_PACKAGE, "own", "1", &cancel, POLL).unwrap();
        handle.join().unwrap();
        assert_eq!(outcome, InstallOutcome::Cancelled);
    }

    #[test]
    fn progress_entries_are_throttled_but_the_last_is_sent() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink_events = Arc::clone(&events);
        let sink: Sink = Arc::new(move |e| sink_events.lock().unwrap().push(e));
        let mut forward = Forward::new("patch", sink);
        for i in 1..=1000 {
            hd_patcher::progress::Progress::entry(&mut forward, i, 1000, "x");
        }
        let events = events.lock().unwrap();
        assert!(events.len() < 50);
        assert_eq!(
            events.last().unwrap().progress,
            Progress::Entry {
                done: 1000,
                total: 1000,
                name: "x".into()
            }
        );
    }

    #[test]
    fn invalid_pick_preserves_existing_original() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("picked.apk");
        std::fs::write(&dest, b"previous").unwrap();
        let sink: Sink = Arc::new(|_| {});
        let (_, verdict) = pick_apk(&b"invalid"[..], None, &dest, &[], &mut Forward::new("copy", sink)).unwrap();
        assert!(!matches!(verdict, ApkVerdict::Supported { .. }));
        assert_eq!(std::fs::read(dest).unwrap(), b"previous");
    }

    #[test]
    fn copy_reports_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("cache/picked.apk");
        let sink: Sink = Arc::new(|_| {});
        let data = vec![7u8; 3 << 20];
        let copied = copy_apk(&data[..], Some(data.len() as u64), &dest, &mut Forward::new("copy", sink.clone())).unwrap();
        assert_eq!(copied, data.len() as u64);
        assert_eq!(std::fs::read(&dest).unwrap(), data);

        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::Error::other("gone"))
            }
        }
        let other = dir.path().join("cache/other.apk");
        assert!(copy_apk(Broken, None, &other, &mut Forward::new("copy", sink)).is_err());
        assert!(!other.exists());
        assert!(!other.with_extension("partial").exists());
    }
}
