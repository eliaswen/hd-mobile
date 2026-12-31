//! Local, private recovery archives. Mutations require server exclusion; listing reads only published archives.
use crate::{backup, paths::Paths, settings::Settings};
use anyhow::{Context, Result, bail};
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
static SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInfo {
    pub id: String,
    pub created: u64,
    pub reason: String,
    pub size_bytes: u64,
    pub contents: backup::Contents,
}

fn file(paths: &Paths, id: &str) -> Result<std::path::PathBuf> {
    let parts: Vec<_> = id.split('-').collect();
    if parts.len() != 3
        || parts[0].is_empty()
        || parts[0].len() > 20
        || !parts[0].bytes().all(|b| b.is_ascii_digit())
        || parts[1].is_empty()
        || parts[1].len() > 20
        || !parts[1].bytes().all(|b| b.is_ascii_digit())
        || parts[0].parse::<u64>().is_err()
        || parts[1].parse::<u64>().is_err()
        || !["manual", "stop", "preRestore", "preMigration"].contains(&parts[2])
    {
        bail!("invalid snapshot id");
    }
    Ok(paths.files.join("snapshots").join(format!("{id}.zip")))
}

pub fn create(paths: &Paths, settings: &Settings, reason: &str) -> Result<SnapshotInfo> {
    create_protected(paths, settings, reason, None)
}

/// Reusable by a stopped-server migration; a failure must abort migration.
#[allow(dead_code)]
pub fn pre_migration(paths: &Paths, settings: &Settings) -> Result<SnapshotInfo> {
    create(paths, settings, "preMigration")
}

pub fn create_protected(
    paths: &Paths,
    settings: &Settings,
    reason: &str,
    protected: Option<&str>,
) -> Result<SnapshotInfo> {
    settings.snapshots.validate()?;
    let created = crate::logging::now_millis();
    let (id, path) = loop {
        let id = format!(
            "{}-{}-{}",
            created,
            SEQUENCE.fetch_add(1, Ordering::Relaxed),
            reason
        );
        let path = file(paths, &id)?;
        if !path.try_exists()? {
            break (id, path);
        }
    };
    let (data, contents) = backup::export(paths, settings, None)?;
    // Verify the exact bytes before publishing, and never discard an older archive
    // to make room for an archive that cannot itself fit.
    backup::read(&data, None).context("verifying snapshot")?;
    if data.len() as u64 > settings.snapshots.max_bytes {
        bail!("snapshot exceeds the configured size limit");
    }
    let old = list(paths)?;
    if let Some(id) = protected {
        let protected_size = old
            .iter()
            .find(|i| i.id == id)
            .context("snapshot to restore is missing")?
            .size_bytes;
        if settings.snapshots.retention < 2
            || protected_size.saturating_add(data.len() as u64) > settings.snapshots.max_bytes
        {
            bail!(
                "snapshot limits cannot retain both the restore point and the pre-restore snapshot"
            );
        }
    }
    crate::settings::write_atomic(&path, &data)?;
    let info = SnapshotInfo {
        id,
        created,
        reason: reason.into(),
        size_bytes: data.len() as u64,
        contents,
    };
    rotate(paths, settings, &info.id, protected)?;
    Ok(info)
}

pub fn list(paths: &Paths) -> Result<Vec<SnapshotInfo>> {
    let dir = paths.files.join("snapshots");
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    let mut result = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".zip") else {
            continue;
        };
        if file(paths, id).is_err() {
            continue;
        }
        match archive_info(&entry.path(), id) {
            Ok(info) => result.push(info),
            Err(error) => {
                tracing::warn!(snapshot = id, error = %error, "ignoring unreadable snapshot")
            }
        }
    }
    result.sort_by(|a, b| {
        b.created.cmp(&a.created).then_with(|| {
            let sequence = |id: &str| {
                id.split('-')
                    .nth(1)
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(0)
            };
            sequence(&b.id)
                .cmp(&sequence(&a.id))
                .then_with(|| b.id.cmp(&a.id))
        })
    });
    Ok(result)
}

const MAX_ARCHIVE_BYTES: u64 = 512 << 20;

// Read only ZIP directory/header metadata. Full CRC and content validation is
// deliberately deferred to restore; publication itself verifies the archive.
fn archive_info(path: &std::path::Path, id: &str) -> Result<SnapshotInfo> {
    let input = std::fs::File::open(path)?;
    let size_bytes = input.metadata()?.len();
    if size_bytes > MAX_ARCHIVE_BYTES {
        bail!("snapshot is too large");
    }
    let mut zip = zip::ZipArchive::new(input)?;
    let mut names = std::collections::HashSet::new();
    let mut total = 0u64;
    let mut contents = backup::Contents {
        keystore: false,
        server_key: false,
        accounts: 0,
    };
    for index in 0..zip.len() {
        let entry = zip.by_index_raw(index)?;
        let name = entry.name()?.into_owned();
        if entry.is_dir()
            || name.contains('\\')
            || name.split('/').any(|p| p == ".." || p.is_empty())
            || !names.insert(name.clone())
        {
            bail!("invalid snapshot entry");
        }
        total = total
            .checked_add(entry.size())
            .context("snapshot size overflow")?;
        if total > MAX_ARCHIVE_BYTES {
            bail!("snapshot is too large");
        }
        match name.as_str() {
            "manifest.json" | "settings.json" | "signing/signing.password" => {}
            "signing/signing.p12" => contents.keystore = true,
            "server/server-key.bin" => contents.server_key = true,
            _ if name.starts_with("server/accounts/") => contents.accounts += 1,
            _ => bail!("unexpected snapshot entry"),
        }
    }
    if !names.contains("manifest.json")
        || !names.contains("settings.json")
        || contents.keystore != names.contains("signing/signing.password")
    {
        bail!("incomplete snapshot");
    }
    let parts: Vec<_> = id.split('-').collect();
    Ok(SnapshotInfo {
        id: id.into(),
        created: parts[0].parse()?,
        reason: parts[2].into(),
        size_bytes,
        contents,
    })
}

pub fn latest(paths: &Paths) -> Result<Option<SnapshotInfo>> {
    Ok(list(paths)?.into_iter().next())
}

fn rotate(paths: &Paths, settings: &Settings, keep: &str, protected: Option<&str>) -> Result<()> {
    let mut items = list(paths)?;
    items.sort_by_key(|i| i.id != keep && Some(i.id.as_str()) != protected);
    let mut bytes = 0u64;
    for (index, item) in items.iter().enumerate() {
        bytes = bytes.saturating_add(item.size_bytes);
        if index >= settings.snapshots.retention as usize || bytes > settings.snapshots.max_bytes {
            std::fs::remove_file(file(paths, &item.id)?)?;
            bytes -= item.size_bytes;
        }
    }
    Ok(())
}

pub fn delete(paths: &Paths, id: &str) -> Result<()> {
    let path = file(paths, id)?;
    if !std::fs::symlink_metadata(&path)?.file_type().is_file() {
        bail!("not a snapshot file");
    }
    std::fs::remove_file(path)?;
    Ok(())
}

pub fn read(paths: &Paths, id: &str) -> Result<backup::Restore> {
    let path = file(paths, id)?;
    if !std::fs::symlink_metadata(&path)?.file_type().is_file() {
        bail!("not a snapshot file");
    }
    use std::io::Read;
    let input = std::fs::File::open(path)?;
    if input.metadata()?.len() > MAX_ARCHIVE_BYTES {
        bail!("snapshot is too large");
    }
    let mut data = Vec::new();
    input.take(MAX_ARCHIVE_BYTES + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_ARCHIVE_BYTES {
        bail!("snapshot is too large");
    }
    backup::read(&data, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{paths::Paths, settings::Settings};

    #[test]
    fn latest_reads_metadata_and_orders_numeric_sequences() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        assert!(latest(&paths).unwrap().is_none());
        std::fs::create_dir_all(paths.accounts_dir().join("42")).unwrap();
        std::fs::write(paths.accounts_dir().join("42/farm"), b"data").unwrap();
        let saved = create(&paths, &Settings::default(), "manual").unwrap();
        let source = file(&paths, &saved.id).unwrap();
        std::fs::copy(&source, file(&paths, "9999999999999-9-stop").unwrap()).unwrap();
        std::fs::copy(&source, file(&paths, "9999999999999-10-stop").unwrap()).unwrap();
        let info = latest(&paths).unwrap().unwrap();
        assert_eq!(info.id, "9999999999999-10-stop");
        assert_eq!(info.contents, saved.contents);
        assert_eq!(info.size_bytes, saved.size_bytes);
    }

    #[test]
    fn rejects_oversized_snapshot_and_unbounded_id() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        assert!(file(&paths, &format!("{}-1-stop", "0".repeat(21))).is_err());
        std::fs::create_dir_all(paths.files.join("snapshots")).unwrap();
        std::fs::File::create(file(&paths, "1-1-stop").unwrap())
            .unwrap()
            .set_len(MAX_ARCHIVE_BYTES + 1)
            .unwrap();
        assert!(read(&paths, "1-1-stop").is_err());
        assert!(latest(&paths).unwrap().is_none());
    }

    #[test]
    fn corrupt_archive_does_not_block_listing_or_creation() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let settings = Settings::default();
        let first = create(&paths, &settings, "manual").unwrap();
        std::fs::write(file(&paths, "9999999999999-0-stop").unwrap(), b"broken").unwrap();
        assert_eq!(list(&paths).unwrap()[0].id, first.id);
        let second = create(&paths, &settings, "stop").unwrap();
        assert!(
            list(&paths)
                .unwrap()
                .iter()
                .any(|item| item.id == second.id)
        );
    }

    #[test]
    fn retention_and_failed_snapshot_preserve_latest_good_archive() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let mut settings = Settings::default();
        settings.snapshots.retention = 1;
        let first = create(&paths, &settings, "manual").unwrap();
        let second = create(&paths, &settings, "stop").unwrap();
        assert_eq!(list(&paths).unwrap().len(), 1);
        assert!(read(&paths, &first.id).is_err());
        assert!(read(&paths, &second.id).is_ok());
        settings.snapshots.max_bytes = 1;
        assert!(create(&paths, &settings, "manual").is_err());
        assert!(read(&paths, &second.id).is_ok());
        assert!(delete(&paths, "../../settings").is_err());
    }

    #[test]
    fn pre_restore_cannot_discard_the_selected_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let mut settings = Settings::default();
        let selected = create(&paths, &settings, "manual").unwrap();
        settings.snapshots.retention = 1;
        assert!(create_protected(&paths, &settings, "preRestore", Some(&selected.id)).is_err());
        assert!(read(&paths, &selected.id).is_ok());
        settings.snapshots.retention = 2;
        create_protected(&paths, &settings, "preRestore", Some(&selected.id)).unwrap();
        assert_eq!(list(&paths).unwrap().len(), 2);
        assert!(read(&paths, &selected.id).is_ok());
    }

    #[test]
    fn snapshot_preserves_all_farms_and_restores() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        std::fs::create_dir_all(paths.accounts_dir().join("42")).unwrap();
        std::fs::write(paths.accounts_dir().join("42/farm"), b"original").unwrap();
        let info = create(&paths, &Settings::default(), "manual").unwrap();
        std::fs::write(paths.accounts_dir().join("42/farm"), b"changed").unwrap();
        let data = std::fs::read(
            paths
                .files
                .join("snapshots")
                .join(format!("{}.zip", info.id)),
        )
        .unwrap();
        crate::backup::read(&data, None)
            .unwrap()
            .apply(&paths)
            .unwrap();
        assert_eq!(
            std::fs::read(paths.accounts_dir().join("42/farm")).unwrap(),
            b"original"
        );
    }
}
