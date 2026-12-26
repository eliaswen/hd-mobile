//! Text the UI translates. Rust sends a [`Message`]: a key and its values.
//! The wording of every language, English included, is in `src/lib/i18n`; the
//! English here is for the log and must match `en.ts` (a test checks it).

use std::fmt;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "key", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Message {
    // Errors
    #[cfg_attr(target_os = "android", allow(dead_code))]
    AndroidOnly,
    Busy,
    SettingsReadOnly,
    IdleMinutesRange { max: u32 },
    StartingAmountRange { max: i32 },
    PickApkFirst,
    PatchFirst,
    PatchedApkGone,
    GameNotInstalled,
    InstallFailed,
    InstalledNotPatched,
    StopServerForResources,
    StopServerForUpdate,
    StopServerForExport,
    StopServerForRestore,
    ResourcesMissing,
    ServerKeyChanged,
    PortInUse { port: u16 },
    PortsInUse { game: u16, http: u16 },
    ServerStoppedWithError,
    NoUpdate,
    UpdateInstallFailed,
    GithubUnreachable,
    DownloadFailed,
    DownloadInterrupted,
    DownloadStalled,
    DownloadTooLarge,
    DownloadDamaged,
    BackupTooLarge,
    BackupGone,
    BackupEncrypted,
    WrongPassphrase,
    NotABackup,
    BackupFormat { format: u32, supported: u32 },
    InvalidJson,
    CsvTooManyCells { line: usize, cells: usize, columns: usize },
    CsvOpenQuote { line: usize },
    // Progress
    CopyingApk,
    CheckingApk,
    ResourcesWritten { resources: usize, files: usize },
    DownloadingUpdate,
    UpdateVerified,
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::AndroidOnly => "This only works on Android.",
            Self::Busy => "Please wait: another task is still running.",
            Self::SettingsReadOnly => "Settings are read-only because settings.json could not be loaded.",
            Self::IdleMinutesRange { max } => {
                return write!(f, "The idle auto-stop must be between 1 and {max} minutes.");
            }
            Self::StartingAmountRange { max } => {
                return write!(f, "Starting cash and diamonds must be at most {max}.");
            }
            Self::PickApkFirst => "Pick the APK first.",
            Self::PatchFirst => "Patch the APK first.",
            Self::PatchedApkGone => "The patched APK is gone. Run the patch step again.",
            Self::GameNotInstalled => "The game is not installed.",
            Self::InstallFailed => "Android could not install the game.",
            Self::InstalledNotPatched => {
                "The installer reported success, but the installed game is not the patched one."
            }
            Self::StopServerForResources => "Stop the server first: it is using the resources.",
            Self::StopServerForUpdate => "Stop the server first: the update closes the app.",
            Self::StopServerForExport => "Stop the server before exporting a backup.",
            Self::StopServerForRestore => "Stop the server before restoring a backup.",
            Self::ResourcesMissing => "The server's resources are missing. Generate them in Setup first.",
            Self::ServerKeyChanged => {
                "The server key no longer matches the one the game was patched with. Patch and install the game again, or restore the backup that holds the original key."
            }
            Self::PortInUse { port } => {
                return write!(
                    f,
                    "Port {port} is already in use, probably by another app running a server. The game only works with this port, so stop that app and try again."
                );
            }
            Self::PortsInUse { game, http } => {
                return write!(f, "Port {game} or {http} is already in use by another app. Stop it and try again.");
            }
            Self::ServerStoppedWithError => "The server stopped with an error.",
            Self::NoUpdate => "There is no update to install. Check for updates again.",
            Self::UpdateInstallFailed => "Android could not install the update.",
            Self::GithubUnreachable => "Could not reach GitHub to check for updates.",
            Self::DownloadFailed => "Could not download the update.",
            Self::DownloadInterrupted => "The download was interrupted.",
            Self::DownloadStalled => "The download stalled. Check your connection and try again.",
            Self::DownloadTooLarge => "The download is larger than the release says.",
            Self::DownloadDamaged => {
                "The download is damaged: it does not match the release's checksum. Try again."
            }
            Self::BackupTooLarge => "This file is too large to be an hd-mobile backup.",
            Self::BackupGone => "The picked backup is gone. Pick it again.",
            Self::BackupEncrypted => "This backup is encrypted. Enter its passphrase.",
            Self::WrongPassphrase => "Wrong passphrase.",
            Self::NotABackup => "This file is not an hd-mobile backup.",
            Self::BackupFormat { format, supported } => {
                return write!(
                    f,
                    "This backup uses format {format}, but this version of the app reads format {supported}."
                );
            }
            Self::InvalidJson => "This is not valid JSON.",
            Self::CsvTooManyCells { line, cells, columns } => {
                return write!(f, "The row at line {line} has too many cells: {cells}, but the table's columns are {columns}.");
            }
            Self::CsvOpenQuote { line } => {
                return write!(f, "The row at line {line} has a quote (\") that is never closed.");
            }
            Self::CopyingApk => "Copying the APK into the app's storage",
            Self::CheckingApk => "Checking the APK",
            Self::ResourcesWritten { resources, files } => {
                return write!(f, "Resource files written: {resources}, game files: {files}");
            }
            Self::DownloadingUpdate => "Downloading the update",
            Self::UpdateVerified => "Download verified",
        };
        f.write_str(text)
    }
}

impl std::error::Error for Message {}

/// A failure for the UI: what to translate, if anything, and the rest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    pub message: Option<Message>,
    /// Technical details, in English.
    pub detail: Option<String>,
}

impl From<Message> for Failure {
    fn from(message: Message) -> Self {
        Self { message: Some(message), detail: None }
    }
}

impl From<&anyhow::Error> for Failure {
    /// The first [`Message`] in the error's chain; everything else is detail.
    fn from(error: &anyhow::Error) -> Self {
        let message = error.downcast_ref::<Message>().cloned();
        let own = message.as_ref().map(Message::to_string);
        let detail: Vec<String> = error
            .chain()
            .map(ToString::to_string)
            .filter(|text| Some(text) != own.as_ref())
            .collect();
        Self {
            message,
            detail: (!detail.is_empty()).then(|| detail.join(": ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, anyhow};

    /// One of each message; the compiler asks for an entry in `Display`, and
    /// the count below for one here.
    fn all() -> Vec<Message> {
        use Message::*;
        vec![
            AndroidOnly, Busy, SettingsReadOnly, IdleMinutesRange { max: 9 }, StartingAmountRange { max: 9 },
            PickApkFirst, PatchFirst, PatchedApkGone, GameNotInstalled, InstallFailed, InstalledNotPatched,
            StopServerForResources, StopServerForUpdate, StopServerForExport, StopServerForRestore,
            ResourcesMissing, ServerKeyChanged, PortInUse { port: 9 }, PortsInUse { game: 9, http: 8 },
            ServerStoppedWithError, NoUpdate, UpdateInstallFailed, GithubUnreachable, DownloadFailed,
            DownloadInterrupted, DownloadStalled, DownloadTooLarge, DownloadDamaged, BackupTooLarge, BackupGone,
            BackupEncrypted, WrongPassphrase, NotABackup, BackupFormat { format: 9, supported: 8 }, InvalidJson,
            CsvTooManyCells { line: 9, cells: 8, columns: 7 }, CsvOpenQuote { line: 9 }, CopyingApk, CheckingApk,
            ResourcesWritten { resources: 9, files: 8 }, DownloadingUpdate, UpdateVerified,
        ]
    }

    #[test]
    fn english_matches_the_ui() {
        let catalog: std::collections::HashMap<String, String> = include_str!("../../src/lib/i18n/en.ts")
            .lines()
            .filter_map(|line| line.trim().strip_suffix(','))
            .filter_map(|entry| serde_json::from_str::<serde_json::Value>(&format!("{{{entry}}}")).ok())
            .filter_map(|value| serde_json::from_value::<std::collections::HashMap<String, String>>(value).ok())
            .flatten()
            .collect();
        for message in all() {
            let value = serde_json::to_value(&message).unwrap();
            let key = format!("message.{}", value["key"].as_str().unwrap());
            let mut text = catalog.get(&key).unwrap_or_else(|| panic!("en.ts has no {key}")).clone();
            for (name, value) in value.as_object().unwrap() {
                text = text.replace(&format!("{{{name}}}"), &value.to_string());
            }
            assert_eq!(text, message.to_string(), "{key}");
        }
        let count = catalog.keys().filter(|k| k.starts_with("message.")).count();
        assert_eq!(count, all().len(), "en.ts and `all` list different messages");
    }

    #[test]
    fn a_failure_keeps_the_message_and_the_details() {
        let error = Err::<(), _>(anyhow!("no route")).context(Message::GithubUnreachable).unwrap_err();
        let failure = Failure::from(&error);
        assert_eq!(failure.message, Some(Message::GithubUnreachable));
        assert_eq!(failure.detail.as_deref(), Some("no route"));

        let wrapped = anyhow::Error::new(Message::WrongPassphrase).context("restoring");
        let failure = Failure::from(&wrapped);
        assert_eq!(failure.message, Some(Message::WrongPassphrase));
        assert_eq!(failure.detail.as_deref(), Some("restoring"));

        assert_eq!(Failure::from(&anyhow!("boom")), Failure { message: None, detail: Some("boom".into()) });
    }
}
