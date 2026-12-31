//! The typed `settings.json`: user preferences and what setup recorded.
//!
//! The file carries a `version`. Loading runs every migration from the file's
//! version up to [`CURRENT_VERSION`] on the raw JSON before it is parsed, so
//! a later schema change only needs a new step in [`MIGRATIONS`]. A file from
//! a newer app is refused rather than overwritten.

use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;
use crate::setup::SetupRecords;

/// The schema version this build writes.
pub const CURRENT_VERSION: u32 = 1;

/// One migration: turns a version-`n` document into a version-`n + 1` one.
pub type Migration = fn(Value) -> Result<Value>;

/// `MIGRATIONS[i]` upgrades version `i + 1` to `i + 2`. Version 1 is the
/// first schema, so there are none yet.
pub const MIGRATIONS: &[Migration] = &[];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub version: u32,
    pub server: ServerSettings,
    pub setup: SetupRecords,
    pub updates: UpdateSettings,
    pub snapshots: SnapshotSettings,
    pub farms: crate::farms::Profiles,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            server: ServerSettings::default(),
            setup: SetupRecords::default(),
            updates: UpdateSettings::default(),
            snapshots: SnapshotSettings::default(),
            farms: crate::farms::Profiles::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SnapshotSettings { pub enabled: bool, pub retention: u32, pub max_bytes: u64 }
impl Default for SnapshotSettings {
    fn default() -> Self { Self { enabled: true, retention: 5, max_bytes: 256 * 1024 * 1024 } }
}
impl SnapshotSettings {
    pub fn validate(&self) -> Result<()> {
        if !(1..=100).contains(&self.retention) || !(1..=512 * 1024 * 1024).contains(&self.max_bytes) { bail!("invalid snapshot retention or size limit"); }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UpdateSettings {
    /// Ask GitHub for a newer hd-mobile whenever the app starts.
    pub check: bool,
    /// Download verified updates after an automatic check; never install them.
    pub auto_download: bool,
}

impl Default for UpdateSettings {
    fn default() -> Self {
        Self { check: true, auto_download: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl LogLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
            Self::Trace => "trace",
        }
    }
}

/// Where the server keeps its saves. Each kind has its own files, and nothing
/// moves saves between them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Storage {
    /// JSON files.
    #[default]
    File,
    Sqlite,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ServerSettings {
    pub storage: Storage,
    /// Stop the server after this many minutes without a game connection.
    /// `None` is off, the default.
    pub idle_stop_minutes: Option<u32>,
    /// Record game connections (the server's captures). They grow with every
    /// session and are only useful for protocol research.
    pub captures: bool,
    /// Opt out of telemetry that helps development.
    pub no_telemetry: bool,
    pub log_level: LogLevel,
    /// Starting cash for new accounts; `None` keeps the server's default.
    pub cash: Option<u32>,
    /// Starting diamonds for new accounts; `None` keeps the server's default.
    pub diamonds: Option<u32>,
    /// Expose the server's development friends (reset/resources helpers).
    pub dev_friends: bool,
    /// Disconnect the game when its farm no longer matches the server's.
    pub kick_on_desync: bool,
    /// Open Hay Day once the server has started from the Play button.
    pub launch_game: bool,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            storage: Storage::File,
            idle_stop_minutes: None,
            captures: false,
            no_telemetry: false,
            log_level: LogLevel::Info,
            cash: None,
            diamonds: None,
            dev_friends: false,
            kick_on_desync: true,
            launch_game: false,
        }
    }
}

/// Longest idle auto-stop delay accepted: one day.
pub const MAX_IDLE_MINUTES: u32 = 24 * 60;

impl ServerSettings {
    /// Reject values the server or the timer cannot use.
    pub fn validate(&self) -> Result<()> {
        if let Some(minutes) = self.idle_stop_minutes
            && !(1..=MAX_IDLE_MINUTES).contains(&minutes)
        {
            bail!(Message::IdleMinutesRange { max: MAX_IDLE_MINUTES });
        }
        if [self.cash, self.diamonds].iter().flatten().any(|v| *v > i32::MAX as u32) {
            bail!(Message::StartingAmountRange { max: i32::MAX });
        }
        Ok(())
    }
}

impl Settings {
    /// Parse a settings document of any supported version.
    /// Returns the settings and whether a migration changed them.
    pub fn from_json(text: &str) -> Result<(Self, bool)> {
        let value: Value = serde_json::from_str(text).context("settings.json is not valid JSON")?;
        let (value, migrated) = migrate(value, MIGRATIONS)?;
        let settings: Settings =
            serde_json::from_value(value).context("settings.json does not match the schema")?;
        settings.server.validate().context("settings.json has invalid server settings")?;
        settings.snapshots.validate().context("settings.json has invalid snapshot settings")?;
        Ok((settings, migrated))
    }

    pub fn to_json(&self) -> Result<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    /// Load `path`, or the defaults when it does not exist. A migrated file
    /// is written back so the next start does not migrate again.
    pub fn load(path: &Path) -> Result<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        let (settings, migrated) = Self::from_json(&text)?;
        if migrated {
            tracing::info!(to = CURRENT_VERSION, "migrated settings.json");
            settings.save(path)?;
        }
        Ok(settings)
    }

    /// Write atomically: a crash leaves either the old or the new file.
    pub fn save(&self, path: &Path) -> Result<()> {
        write_atomic(path, self.to_json()?.as_bytes())
    }
}

/// Bring `value` from its `version` up to `migrations.len() + 1`.
/// A document without a version is treated as version 1.
pub fn migrate(mut value: Value, migrations: &[Migration]) -> Result<(Value, bool)> {
    let target = migrations.len() as u32 + 1;
    let Some(object) = value.as_object() else {
        bail!("settings.json must be a JSON object");
    };
    let mut version = match object.get("version") {
        None => 1,
        Some(v) => v
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .filter(|v| *v >= 1)
            .context("settings.json has an invalid version")?,
    };
    if version > target {
        bail!(
            "settings.json is from a newer version of the app (schema {version}, this build reads up to {target})"
        );
    }
    let migrated = version < target;
    while version < target {
        value = migrations[version as usize - 1](value)
            .with_context(|| format!("migrating settings from version {version}"))?;
        version += 1;
        if let Some(object) = value.as_object_mut() {
            object.insert("version".into(), Value::from(version));
        } else {
            bail!("migration to version {version} did not produce an object");
        }
    }
    Ok((value, migrated))
}

/// Write `data` to `path` through a temporary sibling and a rename.
pub fn write_atomic(path: &Path, data: &[u8]) -> Result<()> {
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    tmp.write_all(data).with_context(|| format!("writing {}", path.display()))?;
    tmp.as_file().sync_all().with_context(|| format!("syncing {}", path.display()))?;
    tmp.persist(path).with_context(|| format!("replacing {}", path.display()))?;
    #[cfg(unix)]
    std::fs::File::open(dir)?.sync_all().with_context(|| format!("syncing {}", dir.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn defaults_round_trip() {
        let settings = Settings::default();
        let (parsed, migrated) = Settings::from_json(&settings.to_json().unwrap()).unwrap();
        assert_eq!(parsed, settings);
        assert!(!migrated);
    }

    #[test]
    fn missing_fields_take_defaults() {
        let (parsed, _) =
            Settings::from_json(r#"{"version":1,"server":{"captures":true}}"#).unwrap();
        assert!(parsed.server.captures);
        assert!(!parsed.server.no_telemetry);
        assert_eq!(parsed.server.log_level, LogLevel::Info);
        assert_eq!(parsed.server.idle_stop_minutes, None);
        assert_eq!(parsed.server.storage, Storage::File);
        assert!(parsed.server.kick_on_desync);
        assert_eq!(parsed.setup, SetupRecords::default());
        assert!(parsed.updates.check);
    }

    #[test]
    fn telemetry_opt_out_round_trips() {
        let mut settings = Settings::default();
        settings.server.no_telemetry = true;
        let (parsed, _) = Settings::from_json(&settings.to_json().unwrap()).unwrap();
        assert!(parsed.server.no_telemetry);
    }

    #[test]
    fn missing_version_is_version_one() {
        let (parsed, migrated) = Settings::from_json(r#"{"server":{}}"#).unwrap();
        assert_eq!(parsed.version, CURRENT_VERSION);
        assert!(!migrated);
    }

    #[test]
    fn newer_version_is_refused() {
        let error = Settings::from_json(r#"{"version":99}"#).unwrap_err();
        assert!(format!("{error:#}").contains("newer version"));
    }

    #[test]
    fn invalid_version_is_refused() {
        assert!(Settings::from_json(r#"{"version":0}"#).is_err());
        assert!(Settings::from_json(r#"{"version":"1"}"#).is_err());
        assert!(Settings::from_json(r#"[]"#).is_err());
    }

    #[test]
    fn invalid_server_values_are_refused() {
        assert!(Settings::from_json(r#"{"server":{"idleStopMinutes":0}}"#).is_err());
        assert!(Settings::from_json(r#"{"server":{"cash":4294967295}}"#).is_err());
    }

    // The migration runner with a made-up two-step history: version 1 had
    // `idleMinutes` at the top level, version 2 renamed it, version 3 moved
    // it under `server`.
    fn rename(mut v: Value) -> Result<Value> {
        let o = v.as_object_mut().unwrap();
        if let Some(x) = o.remove("idleMinutes") {
            o.insert("idleStop".into(), x);
        }
        Ok(v)
    }
    fn nest(mut v: Value) -> Result<Value> {
        let o = v.as_object_mut().unwrap();
        let x = o.remove("idleStop").unwrap_or(Value::Null);
        o.insert("server".into(), json!({ "idleStopMinutes": x }));
        Ok(v)
    }

    #[test]
    fn migrations_run_in_order_from_the_file_version() {
        let steps: &[Migration] = &[rename, nest];
        let (v, migrated) = migrate(json!({"version":1,"idleMinutes":5}), steps).unwrap();
        assert!(migrated);
        assert_eq!(v, json!({"version":3,"server":{"idleStopMinutes":5}}));

        let (v, migrated) = migrate(json!({"version":2,"idleStop":7}), steps).unwrap();
        assert!(migrated);
        assert_eq!(v, json!({"version":3,"server":{"idleStopMinutes":7}}));

        let (v, migrated) = migrate(json!({"version":3,"server":{}}), steps).unwrap();
        assert!(!migrated);
        assert_eq!(v, json!({"version":3,"server":{}}));
    }

    #[test]
    fn failing_migration_reports_its_version() {
        fn broken(_: Value) -> Result<Value> {
            bail!("boom")
        }
        let steps: &[Migration] = &[broken];
        let error = migrate(json!({"version":1}), steps).unwrap_err();
        assert!(format!("{error:#}").contains("from version 1"));
    }

    #[test]
    fn failed_rename_leaves_no_temporary_password() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("signing.password");
        std::fs::create_dir(&path).unwrap();
        assert!(write_atomic(&path, b"private").is_err());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn load_and_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(Settings::load(&path).unwrap(), Settings::default());
        let mut settings = Settings::default();
        settings.server.cash = Some(1000);
        settings.updates.check = false;
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), settings);
        assert!(!path.with_extension("tmp").exists());
    }
}
