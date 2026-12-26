//! The game's own files, dumped from the APK for hd-server's content updates,
//! and the user's edits of them.
//!
//! The dump in `Paths::client_assets_dir` is never changed: the server checks
//! it against the game's manifest and serves it to restore a reverted file.
//! An edited file is a copy in `Paths::asset_edits_dir`, under the same name,
//! which the server delivers instead. Edits survive a new dump.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result};

use crate::paths::Paths;

fn manifest(paths: &Paths) -> PathBuf {
    paths.client_assets_dir().join("fingerprint.json")
}

/// Whether the game's files were dumped. Setups from before hd-mobile did so
/// have none until the resources are generated again.
pub fn available(paths: &Paths) -> bool {
    manifest(paths).is_file()
}

fn is_json(name: &str) -> bool {
    name.ends_with(".json")
}

/// The text files the game accepts updates for: those in its manifest.
fn editable(paths: &Paths) -> Result<Vec<String>> {
    let path = manifest(paths);
    let data = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    let manifest: serde_json::Value = serde_json::from_slice(&data).context("the game's file manifest is damaged")?;
    let files = manifest["files"]
        .as_array()
        .context("the game's file manifest lists no files")?;
    Ok(files
        .iter()
        .filter_map(|file| file["file"].as_str())
        .filter(|name| name.ends_with(".csv") || is_json(name))
        .filter(|name| Path::new(name).components().all(|c| matches!(c, Component::Normal(_))))
        .map(str::to_string)
        .collect())
}

/// The server's content updates: the dumped files with the edits on top.
/// `None` when there is no dump.
pub fn updates(paths: &Paths) -> Result<Option<hd_server::ContentUpdateOptions>> {
    if !available(paths) {
        return Ok(None);
    }
    let files = editable(paths)?
        .into_iter()
        .map(|name| {
            let edit = paths.asset_edits_dir().join(&name);
            (name, edit)
        })
        .filter(|(_, edit)| edit.is_file())
        .collect();
    Ok(Some(hd_server::ContentUpdateOptions {
        assets_dir: paths.client_assets_dir(),
        files,
        ..Default::default()
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_dump_means_no_updates() {
        let paths = Paths::new("/nonexistent", "/nonexistent");
        assert!(!available(&paths));
        assert!(updates(&paths).unwrap().is_none());
    }
}
