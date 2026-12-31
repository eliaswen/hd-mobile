//! Conservative storage accounting and cleanup.
use crate::paths::Paths;
use anyhow::Result;
use serde::Serialize;
use std::path::Path;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageBreakdown {
    pub files_bytes: u64,
    pub cache_bytes: u64,
    pub total_bytes: u64,
    pub other_files_bytes: u64,
    pub other_cache_bytes: u64,
    pub accounts_bytes: u64,
    pub snapshots_bytes: u64,
    pub resources_bytes: u64,
    pub client_assets_bytes: u64,
    pub edits_bytes: u64,
    pub update_cleanup_bytes: u64,
    pub picked_apk_bytes: u64,
    pub patched_apk_bytes: u64,
    pub captures_bytes: u64,
}

fn capture_name(name: &str) -> bool {
    let stem = ["-c2s.bin", "-s2c.bin", "-plain.jsonl"]
        .iter().find_map(|suffix| name.strip_suffix(suffix));
    let Some(stem) = stem else { return false; };
    let mut parts = stem.split('-');
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !parts.next().is_some_and(digits) || !parts.next().is_some_and(digits) { return false; }
    match (parts.next(), parts.next()) {
        (None, None) => true,
        (Some(part), None) => part.strip_prefix("part").is_some_and(digits),
        _ => false,
    }
}

fn captures(paths: &Paths) -> Result<Vec<std::path::PathBuf>> {
    let dir = paths.server_options().dump_dir;
    let metadata = match std::fs::symlink_metadata(&dir) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    anyhow::ensure!(metadata.file_type().is_dir(), "capture directory is not a directory");
    let mut result = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_file() && entry.file_name().to_str().is_some_and(capture_name) {
            result.push(entry.path());
        }
    }
    Ok(result)
}

pub fn clear_captures(paths: &Paths) -> Result<u64> {
    let mut removed = 0u64;
    for path in captures(paths)? {
        let metadata = std::fs::symlink_metadata(&path)?;
        if metadata.file_type().is_file() {
            std::fs::remove_file(path)?;
            removed = removed.saturating_add(metadata.len());
        }
    }
    Ok(removed)
}
fn targets(paths: &Paths) -> [std::path::PathBuf; 3] {
    [
        paths.cache.join("update.apk"),
        paths.cache.join("update.delta"),
        paths.cache.join("update.partial"),
    ]
}
pub fn breakdown(paths: &Paths) -> Result<StorageBreakdown> {
    fn walk(path: &Path, paths: &Paths, cache: bool, result: &mut StorageBreakdown) -> Result<()> {
        let meta = match std::fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        if meta.is_dir() {
            for entry in std::fs::read_dir(path)? { walk(&entry?.path(), paths, cache, result)?; }
        } else if meta.is_file() {
            let n = meta.len();
            let category = if cache {
                result.cache_bytes += n;
                if path == paths.patched_apk() { &mut result.patched_apk_bytes }
                else if targets(paths).iter().any(|target| path == target) { &mut result.update_cleanup_bytes }
                else { &mut result.other_cache_bytes }
            } else {
                result.files_bytes += n;
                if path == paths.picked_apk() { &mut result.picked_apk_bytes }
                else if path.starts_with(paths.accounts_dir()) { &mut result.accounts_bytes }
                else if path.starts_with(paths.files.join("snapshots")) { &mut result.snapshots_bytes }
                else if path.starts_with(paths.resources_dir()) { &mut result.resources_bytes }
                else if path.starts_with(paths.client_assets_dir()) { &mut result.client_assets_bytes }
                else if path.starts_with(paths.asset_edits_dir()) { &mut result.edits_bytes }
                else if path.parent() == Some(paths.server_options().dump_dir.as_path()) && path.file_name().and_then(|n| n.to_str()).is_some_and(capture_name) { &mut result.captures_bytes }
                else { &mut result.other_files_bytes }
            };
            *category += n;
            result.total_bytes += n;
        }
        Ok(())
    }
    let mut result = StorageBreakdown::default();
    walk(&paths.files, paths, false, &mut result)?;
    walk(&paths.cache, paths, true, &mut result)?;
    Ok(result)
}
pub fn cleanup(paths: &Paths) -> Result<u64> {
    let mut removed = 0;
    for p in targets(paths) {
        let meta = match std::fs::symlink_metadata(&p) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        if !meta.file_type().is_file() {
            continue;
        }
        std::fs::remove_file(p)?;
        removed += meta.len();
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn breakdown_accounts_for_every_file_once_without_following_symlinks() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::new(d.path().join("files"), d.path().join("cache"));
        for dir in [&p.files, &p.cache, &p.accounts_dir(), &p.resources_dir(), &p.client_assets_dir(), &p.asset_edits_dir(), &p.server_options().dump_dir, &p.files.join("snapshots")] {
            std::fs::create_dir_all(dir).unwrap();
        }
        for (path, data) in [
            (p.accounts_dir().join("save"), "a"), (p.resources_dir().join("r"), "bb"),
            (p.client_assets_dir().join("a"), "ccc"), (p.asset_edits_dir().join("e"), "dddd"),
            (p.files.join("snapshots/s"), "eeeee"), (p.picked_apk(), "ffffff"),
            (p.server_options().dump_dir.join("123-0-c2s.bin"), "ggggggg"),
            (p.files.join("other"), "hhhhhhhh"), (p.patched_apk(), "iiiiiiiii"),
            (p.cache.join("update.partial"), "jjjjjjjjjj"), (p.cache.join("other"), "kkkkkkkkkkk"),
        ] { std::fs::write(path, data).unwrap(); }
        #[cfg(unix)] std::os::unix::fs::symlink(&p.files, p.cache.join("link")).unwrap();
        let stats = serde_json::to_value(breakdown(&p).unwrap()).unwrap();
        for (key, expected) in [("accountsBytes", 1), ("resourcesBytes", 2), ("clientAssetsBytes", 3), ("editsBytes", 4), ("snapshotsBytes", 5), ("pickedApkBytes", 6), ("capturesBytes", 7), ("otherFilesBytes", 8), ("patchedApkBytes", 9), ("updateCleanupBytes", 10), ("otherCacheBytes", 11), ("totalBytes", 66), ("filesBytes", 36), ("cacheBytes", 30)] {
            assert_eq!(stats[key].as_u64(), Some(expected), "{key}");
        }
    }

    #[test]
    fn capture_accounting_and_cleanup_preserve_server_key_and_unrelated_files() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::new(d.path().join("files"), d.path().join("cache"));
        let dir = p.server_options().dump_dir;
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&p.cache).unwrap();
        for (name, data) in [("123-0-c2s.bin", &b"abc"[..]), ("123-0-part2-plain.jsonl", &b"hi"[..]), ("server-key.bin", &b"key"[..]), ("notes-c2s.bin", &b"keep"[..])] {
            std::fs::write(dir.join(name), data).unwrap();
        }
        std::fs::write(p.picked_apk(), b"pick").unwrap();
        std::fs::write(p.patched_apk(), b"patch").unwrap();
        let stats = breakdown(&p).unwrap();
        assert_eq!((stats.picked_apk_bytes, stats.patched_apk_bytes, stats.captures_bytes), (4, 5, 5));
        assert_eq!(clear_captures(&p).unwrap(), 5);
        assert!(dir.join("server-key.bin").exists());
        assert!(dir.join("notes-c2s.bin").exists());
    }

    #[test]
    fn cleanup_only_removes_abandoned_update_files() {
        let d = tempfile::tempdir().unwrap();
        let p = Paths::new(d.path().join("files"), d.path().join("cache"));
        std::fs::create_dir_all(&p.cache).unwrap();
        for name in [
            "update.apk",
            "update.delta",
            "update.partial",
            "picked.apk",
            "import.backup",
            "patched.apk",
        ] {
            std::fs::write(p.cache.join(name), b"x").unwrap();
        }
        assert_eq!(cleanup(&p).unwrap(), 3);
        for name in ["picked.apk", "import.backup", "patched.apk"] {
            assert!(p.cache.join(name).exists());
        }
    }
}
