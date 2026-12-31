//! The in-process hd-server: start, stop, status and the idle auto-stop.

use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, watch};

use crate::idle::{IdleState, IdleTimer};
use crate::logging::now_millis;
use crate::message::{Failure, Message};
use crate::paths::Paths;
use crate::platform::Platform;
use crate::settings::{ServerSettings, Storage};
use crate::setup::{ASSET_URL, GAME_HOST, GAME_PORT, HTTP_PORT};

/// How often the monitor refreshes the activity and checks the idle timer.
const MONITOR_PERIOD: Duration = Duration::from_secs(5);

/// The notification's text in the UI's language, which only the UI knows.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NotificationText {
    channel: String,
    title: String,
    starting: String,
    listening: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ServerState {
    Stopped {
        /// The minutes without a connection after which it stopped itself;
        /// `None` when the user stopped it.
        idle_minutes: Option<u64>,
    },
    Starting,
    Running {
        since: u64,
        http: String,
        game: String,
    },
    Stopping,
    Failed {
        error: Failure,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    #[serde(flatten)]
    pub state: ServerState,
    /// Open game connections; `None` when the server cannot report them.
    pub connections: Option<usize>,
    /// Last client activity (ms since epoch); `None` when unknown or never.
    pub last_activity: Option<u64>,
    /// Seconds until the idle auto-stop, while it is counting down.
    pub idle_stop_in: Option<u64>,
}

impl ServerStatus {
    fn new(state: ServerState) -> Self {
        Self {
            state,
            connections: None,
            last_activity: None,
            idle_stop_in: None,
        }
    }
}

/// What the server can report about its game connections.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Activity {
    pub connections: Option<usize>,
    pub last_activity: Option<u64>,
}

/// The running server's connection activity.
fn activity(server: &hd_server::Server) -> Activity {
    from_status(&server.status())
}

fn from_status(status: &hd_server::ServerStatus) -> Activity {
    Activity {
        connections: Some(status.open_connections),
        last_activity: status
            .last_client_activity
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64),
    }
}

/// Reads the live idle auto-stop setting.
pub type IdleLimit = Arc<dyn Fn() -> Option<Duration> + Send + Sync>;

pub struct ServerManager {
    inner: Arc<Mutex<Inner>>,
    status: watch::Sender<ServerStatus>,
    platform: Arc<dyn Platform>,
    snapshot_hook: Option<Arc<dyn Fn() -> Result<Option<crate::snapshot::SnapshotInfo>> + Send + Sync>>,
    snapshot_status: std::sync::Mutex<SnapshotStatus>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotStatus { pub last_completed: Option<crate::snapshot::SnapshotInfo>, pub last_error: Option<String> }

#[derive(Default)]
struct Inner {
    server: Option<hd_server::Server>,
    monitor: Option<tokio::task::JoinHandle<()>>,
}

impl ServerManager {
    #[cfg(test)]
    pub fn new(platform: Arc<dyn Platform>) -> Arc<Self> { Self::with_snapshot_hook(platform, None) }

    pub fn with_snapshot_hook(platform: Arc<dyn Platform>, snapshot_hook: Option<Arc<dyn Fn() -> Result<Option<crate::snapshot::SnapshotInfo>> + Send + Sync>>) -> Arc<Self> {
        let (status, _) = watch::channel(ServerStatus::new(ServerState::Stopped { idle_minutes: None }));
        Arc::new(Self {
            inner: Arc::new(Mutex::new(Inner::default())),
            status,
            platform,
            snapshot_hook,
            snapshot_status: std::sync::Mutex::new(SnapshotStatus::default()),
        })
    }

    pub fn snapshot_status(&self) -> SnapshotStatus { self.snapshot_status.lock().unwrap_or_else(|e| e.into_inner()).clone() }

    pub fn status(&self) -> ServerStatus {
        self.status.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<ServerStatus> {
        self.status.subscribe()
    }

    pub async fn is_running(&self) -> bool {
        self.inner.lock().await.server.is_some()
    }

    fn set(&self, state: ServerState) {
        self.status.send_replace(ServerStatus::new(state));
    }

    /// Start the foreground service and the server. Returns the
    /// reason on failure, which is also the new status.
    pub async fn start(
        self: &Arc<Self>,
        paths: &Paths,
        settings: &crate::settings::Settings,
        patched_key: Option<&str>,
        notification: NotificationText,
        idle_limit: IdleLimit,
    ) -> std::result::Result<(), Failure> {
        let mut inner = self.inner.lock().await;
        if inner.server.is_some() {
            return Ok(());
        }
        self.set(ServerState::Starting);
        match self.start_locked(&mut inner, paths, settings, patched_key, &notification, idle_limit).await {
            Ok(()) => Ok(()),
            Err(error) => {
                tracing::error!(error = format!("{error:#}"), "server failed to start");
                if self.platform.is_android() {
                    let _ = self.platform.stop_service();
                }
                let failure = describe_start_error(&error);
                self.set(ServerState::Failed { error: failure.clone() });
                Err(failure)
            }
        }
    }

    async fn start_locked(
        self: &Arc<Self>,
        inner: &mut Inner,
        paths: &Paths,
        settings: &crate::settings::Settings,
        patched_key: Option<&str>,
        notification: &NotificationText,
        idle_limit: IdleLimit,
    ) -> Result<()> {
        if !paths.resources_dir().is_dir() {
            bail!(Message::ResourcesMissing);
        }
        if let Some(expected) = patched_key {
            let key = hd_server::public_key(&paths.server_key())?;
            if hex(&key) != expected {
                bail!(Message::ServerKeyChanged);
            }
        }
        check_port(GAME_PORT)?;
        check_port(HTTP_PORT)?;

        if self.platform.is_android() {
            if let Err(error) = self.platform.request_notification_permission() {
                tracing::warn!(error = format!("{error:#}"), "notification permission");
            }
            self.platform
                .start_service(&notification.channel, &notification.title, &notification.starting)?;
        }

        let mut options = server_options(paths, &settings.server);
        options.hd_mobile_farm = Some(crate::farms::parse_id(&settings.farms.selected)?);
        // Replaces `ASSET_URL` with the server's own copy of the game's files.
        options.updates = crate::assets::updates(paths).context("loading the game files")?;
        let server = hd_server::Server::start(options)
            .await
            .context("starting the server")?;
        let since = now_millis();
        let http = server.http_addr().to_string();
        let game = server.game_addr().to_string();
        tracing::info!(%http, %game, "server listening");
        if self.platform.is_android()
            && let Err(error) = self
                .platform
                .start_service(
                    &notification.channel,
                    &notification.title,
                    &notification.listening.replace("{address}", &game),
                )
        {
            tracing::warn!(error = format!("{error:#}"), "updating the notification");
        }
        let mut status = ServerStatus::new(ServerState::Running { since, http, game });
        let initial = activity(&server);
        status.connections = initial.connections;
        status.last_activity = initial.last_activity;
        self.status.send_replace(status);
        inner.server = Some(server);
        inner.monitor = Some(tokio::spawn(monitor(Arc::clone(self), idle_limit)));
        Ok(())
    }

    /// Stop the server and the foreground service. `idle_minutes` is
    /// set when the stop was not the user's but the idle auto-stop.
    pub async fn stop(&self, idle_minutes: Option<u64>) -> Result<()> {
        let mut inner = Arc::clone(&self.inner).lock_owned().await;
        if let Some(monitor) = inner.monitor.take() {
            monitor.abort();
        }
        let Some(server) = inner.server.take() else {
            return Ok(());
        };
        self.set(ServerState::Stopping);
        let result = server.stop().await;
        if self.platform.is_android()
            && let Err(error) = self.platform.stop_service()
        {
            tracing::warn!(error = format!("{error:#}"), "stopping the service");
        }
        match result {
            Ok(()) => {
                if let Some(hook) = &self.snapshot_hook {
                    let hook = Arc::clone(hook);
                    // The worker owns the guard, even if the awaiting task is cancelled.
                    let result = tokio::task::spawn_blocking(move || {
                        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| hook()))
                            .unwrap_or_else(|_| Err(anyhow::anyhow!("snapshot worker panicked")));
                        (inner, outcome)
                    }).await;
                    let (guard, outcome) = match result {
                        Ok((guard, outcome)) => (Some(guard), outcome),
                        Err(error) => (Some(Arc::clone(&self.inner).lock_owned().await), Err(anyhow::anyhow!("snapshot worker failed: {error}"))),
                    };
                    match outcome {
                        Ok(Some(info)) => { let mut s = self.snapshot_status.lock().unwrap_or_else(|e| e.into_inner()); s.last_completed = Some(info); s.last_error = None; }
                        Ok(None) => {},
                        Err(error) => { tracing::error!(error = format!("{error:#}"), "automatic snapshot failed"); self.snapshot_status.lock().unwrap_or_else(|e| e.into_inner()).last_error = Some(format!("{error:#}")); }
                    }
                    tracing::info!(idle_minutes, "server stopped");
                    self.set(ServerState::Stopped { idle_minutes });
                    drop(guard);
                    return Ok(());
                }
                tracing::info!(idle_minutes, "server stopped");
                self.set(ServerState::Stopped { idle_minutes });
                Ok(())
            }
            Err(error) => {
                tracing::error!(error = format!("{error:#}"), "server stopped with an error");
                self.set(ServerState::Failed {
                    error: Failure {
                        message: Some(Message::ServerStoppedWithError),
                        detail: Some(format!("{error:#}")),
                    },
                });
                Err(error)
            }
        }
    }

    /// One monitor tick: refresh the activity and decide on the idle stop.
    /// Returns true when the server should stop now.
    async fn tick(&self, timer: &mut IdleTimer, limit: Option<Duration>) -> bool {
        let inner = self.inner.lock().await;
        let Some(server) = inner.server.as_ref() else {
            return false;
        };
        let activity = activity(server);
        let mut status = self.status.borrow().clone();
        status.connections = activity.connections;
        status.last_activity = activity.last_activity;
        status.idle_stop_in = None;
        let mut expired = false;
        // Without a connection count the timer cannot tell idle from busy.
        if let Some(connections) = activity.connections {
            match timer.observe(Instant::now(), connections, limit) {
                IdleState::Active => {}
                IdleState::Idle { remaining } => {
                    if limit.is_some() {
                        status.idle_stop_in = Some(remaining.as_secs());
                    }
                }
                IdleState::Expired => expired = true,
            }
        }
        self.status.send_if_modified(|current| {
            if *current != status {
                *current = status;
                true
            } else {
                false
            }
        });
        expired
    }
}

async fn monitor(manager: Arc<ServerManager>, idle_limit: IdleLimit) {
    let mut timer = IdleTimer::new(Instant::now());
    let mut interval = tokio::time::interval(MONITOR_PERIOD);
    loop {
        interval.tick().await;
        let limit = idle_limit();
        if manager.tick(&mut timer, limit).await {
            let minutes = limit.map(|l| l.as_secs() / 60).unwrap_or_default();
            // Stopping aborts this task, so it runs in its own.
            let manager = Arc::clone(&manager);
            tokio::spawn(async move {
                if let Err(error) = manager.stop(Some(minutes)).await {
                    tracing::error!(error = format!("{error:#}"), "idle auto-stop failed");
                }
            });
            return;
        }
    }
}

/// The server's options: the fixed loopback setup plus the user's settings.
pub fn server_options(paths: &Paths, settings: &ServerSettings) -> hd_server::Options {
    let mut options = paths.server_options();
    if let Ok(resources) = std::fs::canonicalize(&options.resources_dir) { options.resources_dir = resources; }
    // Both keep their files in `Paths::accounts_dir`, which backups copy.
    options.storage_backend = Some(match settings.storage {
        Storage::File => hd_server::BackendKind::File,
        Storage::Sqlite => hd_server::BackendKind::Sqlite,
    });
    options.game_host = Some(GAME_HOST.into());
    options.asset_url = Some(ASSET_URL.into());
    options.http_listen = format!("127.0.0.1:{HTTP_PORT}");
    options.game_listen = format!("127.0.0.1:{GAME_PORT}");
    // One player per phone: every login plays the same farm, also after the
    // game was reinstalled and lost its saved ID and token.
    options.hd_mobile = true;
    // Shown in the server's in-game notices and sent with telemetry.
    options.hd_mobile_version = Some(crate::steps::APP_VERSION.into());
    // This app patches the game itself, and setup runs again after an update,
    // so only its own patcher's clients are expected.
    options.pinned_patcher_version = parse_version(crate::steps::PATCHER_VERSION);
    options.no_dump = !settings.captures;
    options.no_telemetry = settings.no_telemetry;
    options.cash = settings.cash;
    options.diamonds = settings.diamonds;
    options.dev_friends = settings.dev_friends;
    options.eject_on_checksum_mismatch = settings.kick_on_desync;
    options.log_level = Some(settings.log_level.as_str().into());
    options
}

/// `major.minor.patch`, without any pre-release or build suffix.
fn parse_version(version: &str) -> Option<(u32, u32, u32)> {
    let mut parts = version.split(['-', '+']).next()?.split('.').map(|part| part.parse().ok());
    let parsed = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(parsed)
}

/// Fail clearly when another app holds one of the fixed ports.
fn check_port(port: u16) -> Result<()> {
    match std::net::TcpListener::bind(("127.0.0.1", port)) {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => bail!(Message::PortInUse { port }),
        Err(e) => Err(e).with_context(|| format!("checking port {port}")),
    }
}

fn describe_start_error(error: &anyhow::Error) -> Failure {
    let in_use = error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|e| e.kind() == std::io::ErrorKind::AddrInUse)
    });
    if in_use {
        Failure {
            message: Some(Message::PortsInUse { game: GAME_PORT, http: HTTP_PORT }),
            detail: Some(format!("{error:#}")),
        }
    } else {
        Failure::from(error)
    }
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::mock::Mock;

    #[test]
    fn activity_comes_from_the_server_status() {
        let idle = from_status(&hd_server::ServerStatus::default());
        assert_eq!(idle, Activity { connections: Some(0), last_activity: None });

        let at = std::time::UNIX_EPOCH + Duration::from_millis(1_700_000_000_123);
        let busy = from_status(&hd_server::ServerStatus {
            open_connections: 2,
            last_client_activity: Some(at),
        });
        assert_eq!(busy, Activity { connections: Some(2), last_activity: Some(1_700_000_000_123) });
    }

    #[test]
    fn options_use_the_fixed_loopback_setup() {
        let paths = Paths::new("/files", "/cache");
        let settings = ServerSettings {
            captures: false,
            cash: Some(500),
            dev_friends: true,
            ..Default::default()
        };
        let options = server_options(&paths, &settings);
        assert_eq!(options.storage_backend, Some(hd_server::BackendKind::File));
        assert_eq!(options.sqlite_file.parent(), Some(paths.accounts_dir().as_path()));
        let sqlite = ServerSettings { storage: Storage::Sqlite, ..Default::default() };
        assert_eq!(server_options(&paths, &sqlite).storage_backend, Some(hd_server::BackendKind::Sqlite));
        assert_eq!(options.game_host.as_deref(), Some("127.0.0.1"));
        assert_eq!(options.asset_url.as_deref(), Some(ASSET_URL));
        assert_eq!(options.game_listen, "127.0.0.1:9339");
        assert_eq!(options.http_listen, "127.0.0.1:8080");
        assert!(options.hd_mobile);
        assert_eq!(options.hd_mobile_version.as_deref(), Some(crate::steps::APP_VERSION));
        assert!(options.extended_client_integration);
        assert!(options.pinned_patcher_version.is_some());
        assert!(options.no_dump);
        assert!(!options.no_telemetry);
        let opted_out = ServerSettings { no_telemetry: true, ..Default::default() };
        assert!(server_options(&paths, &opted_out).no_telemetry);
        assert_eq!(options.cash, Some(500));
        assert!(options.dev_friends);
        assert!(options.eject_on_checksum_mismatch);
        let lenient = ServerSettings { kick_on_desync: false, ..Default::default() };
        assert!(!server_options(&paths, &lenient).eject_on_checksum_mismatch);
        assert!(options.resources_dir.starts_with("/files/server"));
        assert!(options.key_file.starts_with("/files/server"));
        assert!(!server_options(&paths, &ServerSettings { captures: true, ..Default::default() }).no_dump);
    }

    #[tokio::test]
    async fn start_without_resources_fails_readably() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let mock = Arc::new(Mock::default());
        let manager = ServerManager::new(mock.clone());
        let error = manager
            .start(&paths, &crate::settings::Settings::default(), None, NotificationText::default(), Arc::new(|| None))
            .await
            .unwrap_err();
        assert_eq!(error, Message::ResourcesMissing.into());
        assert!(matches!(manager.status().state, ServerState::Failed { .. }));
        // The service was never started, and stopping is a no-op.
        assert!(!mock.calls().iter().any(|c| c.starts_with("start_service")));
        manager.stop(None).await.unwrap();
    }

    #[tokio::test]
    async fn a_changed_server_key_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        std::fs::create_dir_all(paths.resources_dir()).unwrap();
        let manager = ServerManager::new(Arc::new(Mock::default()));
        let error = manager
            .start(&paths, &crate::settings::Settings::default(), Some("00"), NotificationText::default(), Arc::new(|| None))
            .await
            .unwrap_err();
        assert_eq!(error, Message::ServerKeyChanged.into());
    }

    #[test]
    fn versions_are_parsed() {
        assert_eq!(parse_version("0.4.0"), Some((0, 4, 0)));
        assert_eq!(parse_version("1.12.3-rc.1"), Some((1, 12, 3)));
        assert_eq!(parse_version("unknown"), None);
        assert_eq!(parse_version("0.4"), None);
    }

    #[test]
    fn port_in_use_is_reported() {
        let held = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = held.local_addr().unwrap().port();
        let error = check_port(port).unwrap_err();
        assert!(error.to_string().contains("already in use"));
    }
}
