//! Journaled, stopped-server migration with verified safety snapshots.
use crate::{
    farms::{self, FarmState},
    paths::Paths,
    settings::{Settings, Storage},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct Journal {
    source: Storage,
    target: Storage,
    archive: String,
    #[serde(default)]
    snapshot: Option<String>,
}

fn paths_for(paths: &Paths) -> (PathBuf, PathBuf, PathBuf) {
    let live = paths.accounts_dir();
    (
        live.with_file_name(".mobile-migrate-stage"),
        live.with_file_name(".mobile-migrate-old"),
        paths.files.join("migration-journal.json"),
    )
}

fn present(path: &Path) -> Result<bool> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn sync_tree(path: &Path) -> Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    ensure!(
        !meta.file_type().is_symlink(),
        "unexpected symlink in migration stage"
    );
    if meta.is_dir() {
        for entry in std::fs::read_dir(path)? {
            sync_tree(&entry?.path())?;
        }
    }
    std::fs::File::open(path)?.sync_all()?;
    Ok(())
}

// Only remove directories whose entire contents are recognizable server storage.
// Unknown entries (including symlinks and empty directories) keep the original.
fn known_storage_tree(root: &Path, source: Storage) -> Result<bool> {
    if !std::fs::symlink_metadata(root)?.file_type().is_dir() {
        return Ok(false);
    }
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Ok(false);
        };
        let root_file = match source {
            Storage::File => [
                "accounts.json",
                "neighborhoods.json",
                ".hd-development-resets.json",
                ".hd-neighborhood-creation.json",
                ".hd-save-transaction.json",
                ".hd-server.lock",
            ]
            .contains(&name),
            Storage::Sqlite => [
                "accounts.sqlite3",
                "accounts.sqlite3-wal",
                "accounts.sqlite3-shm",
                "accounts.sqlite3-journal",
                ".hd-server.lock",
            ]
            .contains(&name),
        };
        if kind.is_file() && root_file {
            continue;
        }
        if source == Storage::File
            && kind.is_dir()
            && !name.is_empty()
            && name.bytes().all(|b| b.is_ascii_digit())
        {
            let mut any = false;
            for child in std::fs::read_dir(entry.path())? {
                let child = child?;
                any = true;
                if !child.file_type()?.is_file()
                    || !["home.json", "turns.jsonl"]
                        .contains(&child.file_name().to_string_lossy().as_ref())
                {
                    return Ok(false);
                }
            }
            if any {
                continue;
            }
        }
        return Ok(false);
    }
    Ok(true)
}

/// Must run before backup recovery or opening the server store.
pub fn recover(paths: &Paths) -> Result<()> {
    let live = paths.accounts_dir();
    let (stage, old, journal) = paths_for(paths);
    if !present(&journal)? {
        if present(&stage)? {
            ensure!(
                std::fs::symlink_metadata(&live).is_ok_and(|m| m.file_type().is_dir())
                    && !present(&old)?,
                "ambiguous unfinished migration"
            );
            // Its provenance is unknown: preserve it rather than deleting it.
            let parent = live
                .parent()
                .ok_or_else(|| anyhow::anyhow!("missing account parent"))?;
            let orphan = tempfile::Builder::new()
                .prefix(".mobile-migrate-orphan-")
                .tempdir_in(parent)?
                .keep();
            std::fs::rename(&stage, orphan.join("stage"))?;
            std::fs::File::open(&orphan)?.sync_all()?;
            std::fs::File::open(parent)?.sync_all()?;
        } else {
            ensure!(!present(&old)?, "ambiguous unfinished migration");
        }
        return Ok(());
    }
    let record: Journal = serde_json::from_slice(&std::fs::read(&journal)?)?;
    ensure!(
        record.archive.starts_with(".mobile-migration-backup-")
            && !record.archive.contains(['/', '\\']),
        "invalid migration journal"
    );
    let settings = Settings::load(&paths.settings())?;
    let parent = live
        .parent()
        .ok_or_else(|| anyhow::anyhow!("missing account parent"))?;
    if settings.server.storage == record.target {
        ensure!(
            live.is_dir() && !stage.exists(),
            "incomplete committed migration"
        );
        if old.exists() {
            let safe_snapshot = record.snapshot.as_deref().is_some_and(|id| {
                id.ends_with("-preMigration") && crate::snapshot::read(paths, id).is_ok()
            });
            if safe_snapshot && known_storage_tree(&old, record.source)? {
                std::fs::remove_dir_all(&old)?;
            } else {
                let archive = parent.join(&record.archive);
                ensure!(!archive.exists(), "migration backup already exists");
                std::fs::rename(&old, archive)?;
            }
        }
    } else {
        ensure!(
            settings.server.storage == record.source,
            "migration settings do not match journal"
        );
        if old.exists() {
            if live.exists() {
                std::fs::remove_dir_all(&live)?;
            }
            std::fs::rename(&old, &live)?;
        }
        if stage.exists() {
            std::fs::remove_dir_all(&stage)?;
        }
    }
    std::fs::File::open(parent)?.sync_all()?;
    std::fs::remove_file(journal)?;
    std::fs::File::open(&paths.files)?.sync_all()?;
    Ok(())
}

pub fn migrate(paths: &Paths, settings: &mut Settings, target: Storage) -> Result<FarmState> {
    if settings.server.storage == target {
        return farms::list(paths, settings);
    }
    let live = paths.accounts_dir();
    let (stage, old, journal) = paths_for(paths);
    ensure!(
        !present(&stage)? && !present(&old)? && !present(&journal)?,
        "unfinished migration requires recovery"
    );
    let empty = match std::fs::symlink_metadata(&live) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => true,
        Err(error) => return Err(error.into()),
        Ok(meta) if meta.is_dir() => std::fs::read_dir(&live)?.next().transpose()?.is_none(),
        Ok(_) => false,
    };
    if empty {
        farms::parse_id(&settings.farms.selected)?;
        crate::snapshot::pre_migration(paths, settings)?;
        let mut next = settings.clone();
        next.server.storage = target;
        next.save(&paths.settings())?;
        *settings = next;
        return Ok(FarmState {
            selected: settings.farms.selected.clone(),
            farms: vec![],
            storage: target,
        });
    }
    let mut source = crate::server::server_options(paths, &settings.server);
    if let Ok(resources) = std::fs::canonicalize(&source.resources_dir) {
        source.resources_dir = resources;
    }
    ensure!(live.is_dir(), "no source saves to migrate");
    match target {
        Storage::Sqlite => {
            for suffix in ["", "-wal", "-shm", "-journal"] {
                let mut path = source.sqlite_file.as_os_str().to_owned();
                path.push(suffix);
                ensure!(
                    !Path::new(&path).try_exists()?,
                    "destination SQLite data already exists"
                );
            }
        }
        Storage::File => {
            ensure!(
                !source.accounts_file.try_exists()?,
                "destination file saves already exist"
            );
            for entry in std::fs::read_dir(&live)? {
                let entry = entry?;
                if entry
                    .file_name()
                    .to_str()
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
                {
                    anyhow::bail!("destination farm data already exists");
                }
            }
        }
    }
    let snapshot = crate::snapshot::pre_migration(paths, settings)?;
    let mut dest = source.clone();
    dest.storage_backend = Some(match target {
        Storage::File => hd_server::BackendKind::File,
        Storage::Sqlite => hd_server::BackendKind::Sqlite,
    });
    dest.accounts_file = stage.join("accounts.json");
    dest.sqlite_file = stage.join("accounts.sqlite3");
    let staged = (|| -> Result<()> {
        match target {
            Storage::Sqlite => {
                std::fs::create_dir(&stage)?;
                dest.migrate_saves(source.accounts_file)?;
            }
            Storage::File => {
                dest.migrate_saves_from_sqlite(source.sqlite_file)?;
            }
        }
        sync_tree(&stage)?;
        Ok(())
    })();
    if let Err(error) = staged {
        if stage.exists() {
            let _ = std::fs::remove_dir_all(&stage);
        }
        return Err(error);
    }
    let parent = live
        .parent()
        .ok_or_else(|| anyhow::anyhow!("missing account parent"))?;
    let unique = tempfile::Builder::new()
        .prefix(".mobile-migration-backup-")
        .tempdir_in(parent)?;
    let archive = unique
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    unique.close()?;
    let record = Journal {
        source: settings.server.storage,
        target,
        archive,
        snapshot: Some(snapshot.id),
    };
    if let Err(error) = crate::settings::write_atomic(&journal, &serde_json::to_vec(&record)?) {
        if !journal.exists() {
            let _ = std::fs::remove_dir_all(&stage);
        }
        return Err(error);
    }
    let result = (|| -> Result<()> {
        std::fs::rename(&live, &old)?;
        std::fs::File::open(parent)?.sync_all()?;
        std::fs::rename(&stage, &live)?;
        std::fs::File::open(parent)?.sync_all()?;
        let mut next = settings.clone();
        next.server.storage = target;
        next.save(&paths.settings())?;
        *settings = next;
        Ok(())
    })();
    let recovery = recover(paths);
    if let Ok(actual) = Settings::load(&paths.settings()) {
        *settings = actual;
    }
    result?;
    recovery?;
    farms::list(paths, settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_journal_stage_is_quarantined_only_with_live_and_no_old() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let live = paths.accounts_dir();
        let (stage, old, _) = paths_for(&paths);
        std::fs::create_dir_all(&live).unwrap();
        std::fs::write(live.join("original"), b"live").unwrap();
        std::fs::create_dir(&stage).unwrap();
        std::fs::write(stage.join("unknown"), b"keep").unwrap();
        recover(&paths).unwrap();
        assert!(!stage.exists());
        assert_eq!(std::fs::read(live.join("original")).unwrap(), b"live");
        assert!(
            std::fs::read_dir(live.parent().unwrap())
                .unwrap()
                .any(|entry| {
                    let path = entry.unwrap().path();
                    path.file_name()
                        .unwrap()
                        .to_string_lossy()
                        .starts_with(".mobile-migrate-orphan-")
                        && std::fs::read(path.join("stage/unknown")).ok().as_deref()
                            == Some(b"keep")
                })
        );
        std::fs::create_dir(&stage).unwrap();
        std::fs::create_dir(&old).unwrap();
        assert!(recover(&paths).is_err());
        assert!(stage.exists() && old.exists());
    }

    #[test]
    fn empty_install_can_choose_storage_but_nonempty_data_is_not_bypassed() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let mut settings = Settings::default();
        let state = migrate(&paths, &mut settings, Storage::Sqlite).unwrap();
        assert_eq!(state.storage, Storage::Sqlite);
        assert_eq!(
            Settings::load(&paths.settings()).unwrap().server.storage,
            Storage::Sqlite
        );
        let other = Paths::new(dir.path().join("other"), dir.path().join("cache2"));
        std::fs::create_dir_all(other.accounts_dir()).unwrap();
        std::fs::write(other.accounts_dir().join("legacy"), b"keep").unwrap();
        let mut settings = Settings::default();
        assert!(migrate(&other, &mut settings, Storage::Sqlite).is_err());
        assert_eq!(
            std::fs::read(other.accounts_dir().join("legacy")).unwrap(),
            b"keep"
        );
        assert_eq!(settings.server.storage, Storage::File);
        let blocked = Paths::new(dir.path().join("blocked"), dir.path().join("cache3"));
        let mut settings = Settings::default();
        settings.snapshots.max_bytes = 1;
        assert!(migrate(&blocked, &mut settings, Storage::Sqlite).is_err());
        assert_eq!(settings.server.storage, Storage::File);
        assert!(!blocked.settings().exists());
    }

    #[test]
    fn verified_commit_discards_only_known_old_data() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let live = paths.accounts_dir();
        let (_, old, journal) = paths_for(&paths);
        std::fs::create_dir_all(&live).unwrap();
        std::fs::write(live.join("accounts.sqlite3"), b"old").unwrap();
        let snapshot = crate::snapshot::pre_migration(&paths, &Settings::default()).unwrap();
        std::fs::rename(&live, &old).unwrap();
        std::fs::create_dir(&live).unwrap();
        std::fs::write(live.join("accounts.json"), b"converted").unwrap();
        let settings = Settings::default();
        settings.save(&paths.settings()).unwrap();
        let record = serde_json::json!({"source":"sqlite", "target":"file", "archive":".mobile-migration-backup-test", "snapshot": snapshot.id});
        crate::settings::write_atomic(&journal, &serde_json::to_vec(&record).unwrap()).unwrap();
        recover(&paths).unwrap();
        assert!(!old.exists());
        assert!(
            !live
                .parent()
                .unwrap()
                .join(".mobile-migration-backup-test")
                .exists()
        );
        assert!(crate::snapshot::read(&paths, &snapshot.id).is_ok());
    }

    #[test]
    fn commit_preserves_unknown_old_files_and_missing_snapshots() {
        for unknown in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
            let live = paths.accounts_dir();
            let (_, old, journal) = paths_for(&paths);
            std::fs::create_dir_all(&live).unwrap();
            std::fs::write(live.join("accounts.sqlite3"), b"db").unwrap();
            if unknown {
                std::fs::write(live.join("unrelated"), b"keep").unwrap();
            }
            let snapshot = crate::snapshot::pre_migration(&paths, &Settings::default()).unwrap();
            if !unknown {
                crate::snapshot::delete(&paths, &snapshot.id).unwrap();
            }
            std::fs::rename(&live, &old).unwrap();
            std::fs::create_dir(&live).unwrap();
            Settings::default().save(&paths.settings()).unwrap();
            let record = Journal {
                source: Storage::Sqlite,
                target: Storage::File,
                archive: ".mobile-migration-backup-test".into(),
                snapshot: Some(snapshot.id),
            };
            crate::settings::write_atomic(&journal, &serde_json::to_vec(&record).unwrap()).unwrap();
            recover(&paths).unwrap();
            let archive = live.parent().unwrap().join(record.archive);
            assert_eq!(
                std::fs::read(archive.join("accounts.sqlite3")).unwrap(),
                b"db"
            );
            if unknown {
                assert_eq!(std::fs::read(archive.join("unrelated")).unwrap(), b"keep");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn repeated_real_migrations_do_not_accumulate_originals() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        std::fs::create_dir_all(paths.server_dir()).unwrap();
        std::os::unix::fs::symlink(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../hd-server/resources"),
            paths.resources_dir(),
        )
        .unwrap();
        let mut settings = Settings::default();
        farms::create(&paths, &mut settings, "farm".into()).unwrap();
        settings.save(&paths.settings()).unwrap();
        for target in [
            Storage::Sqlite,
            Storage::File,
            Storage::Sqlite,
            Storage::File,
        ] {
            migrate(&paths, &mut settings, target).unwrap();
        }
        let archives = std::fs::read_dir(paths.accounts_dir().parent().unwrap())
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".mobile-migration-backup-")
            })
            .count();
        assert_eq!(archives, 0);
        assert_eq!(farms::list(&paths, &settings).unwrap().farms.len(), 1);
    }

    #[test]
    fn recovery_rolls_back_before_settings_commit_and_finalizes_after() {
        for committed in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
            let live = paths.accounts_dir();
            let (stage, old, journal) = paths_for(&paths);
            std::fs::create_dir_all(&old).unwrap();
            std::fs::write(old.join("original"), b"farm").unwrap();
            std::fs::create_dir(&live).unwrap();
            std::fs::write(live.join("converted"), b"farm").unwrap();
            let mut settings = Settings::default();
            if committed {
                settings.server.storage = Storage::Sqlite;
            }
            settings.save(&paths.settings()).unwrap();
            let record = Journal {
                source: Storage::File,
                target: Storage::Sqlite,
                archive: ".mobile-migration-backup-test".into(),
                snapshot: None,
            };
            let mut legacy = serde_json::to_value(&record).unwrap();
            legacy.as_object_mut().unwrap().remove("snapshot");
            crate::settings::write_atomic(&journal, &serde_json::to_vec(&legacy).unwrap()).unwrap();
            recover(&paths).unwrap();
            assert!(!journal.exists() && !old.exists() && !stage.exists());
            if committed {
                assert!(live.join("converted").exists());
                assert!(
                    live.parent()
                        .unwrap()
                        .join(record.archive)
                        .join("original")
                        .exists()
                );
            } else {
                assert!(live.join("original").exists());
                assert!(!live.join("converted").exists());
            }
        }
    }
}
