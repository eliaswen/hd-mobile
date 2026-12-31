//! Mobile farm profiles and offline save migration.

use crate::{
    paths::Paths,
    settings::{Settings, Storage},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profiles {
    pub selected: String,
    pub entries: BTreeMap<String, Profile>,
}
impl Default for Profiles {
    fn default() -> Self {
        Self {
            selected: "1".into(),
            entries: BTreeMap::new(),
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub label: Option<String>,
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Farm {
    pub id: String,
    pub label: Option<String>,
    pub name: Option<String>,
    pub level: u32,
    pub coins: u32,
    pub diamonds: u32,
    pub created_at: String,
    pub archived: bool,
}
#[derive(Debug, Clone, Serialize)]
pub struct FarmState {
    pub selected: String,
    pub farms: Vec<Farm>,
    pub storage: Storage,
}

fn options(paths: &Paths, settings: &Settings) -> Result<hd_server::Options> {
    let mut options = crate::server::server_options(paths, &settings.server);
    if let Ok(resources) = std::fs::canonicalize(&options.resources_dir) {
        options.resources_dir = resources;
    }
    options.hd_mobile_farm = Some(parse_id(&settings.farms.selected)?);
    Ok(options)
}
pub fn parse_id(id: &str) -> Result<u64> {
    ensure!(
        !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()) && !id.starts_with('0'),
        "invalid farm ID"
    );
    let value: u64 = id.parse()?;
    ensure!(value <= i64::MAX as u64, "invalid farm ID");
    Ok(value)
}
pub fn list(paths: &Paths, settings: &Settings) -> Result<FarmState> {
    let farms = options(paths, settings)?
        .mobile_farms()?
        .into_iter()
        .map(|f| {
            let id = f.id.to_string();
            let profile = settings.farms.entries.get(&id).cloned().unwrap_or_default();
            Farm {
                id,
                label: profile.label,
                name: f.name,
                level: f.level,
                coins: f.coins,
                diamonds: f.diamonds,
                created_at: f.created_at,
                archived: profile.archived,
            }
        })
        .collect();
    Ok(FarmState {
        selected: settings.farms.selected.clone(),
        farms,
        storage: settings.server.storage,
    })
}
fn label(label: String) -> Result<Option<String>> {
    let text = label.trim();
    ensure!(text.len() <= 256, "farm label is too long");
    Ok((!text.is_empty()).then(|| text.to_owned()))
}
pub fn create(paths: &Paths, settings: &mut Settings, name: String) -> Result<FarmState> {
    let label = label(name)?;
    let farm = options(paths, settings)?.mobile_create_farm()?;
    settings.farms.selected = farm.id.to_string();
    settings.farms.entries.insert(
        farm.id.to_string(),
        Profile {
            label,
            archived: false,
        },
    );
    list(paths, settings)
}
pub fn duplicate(
    paths: &Paths,
    settings: &mut Settings,
    id: &str,
    name: String,
) -> Result<FarmState> {
    let label = label(name)?;
    let farm = options(paths, settings)?.mobile_duplicate_farm(parse_id(id)?)?;
    settings.farms.selected = farm.id.to_string();
    settings.farms.entries.insert(
        farm.id.to_string(),
        Profile {
            label,
            archived: false,
        },
    );
    list(paths, settings)
}
fn require_farm(paths: &Paths, settings: &Settings, id: &str) -> Result<Farm> {
    parse_id(id)?;
    list(paths, settings)?
        .farms
        .into_iter()
        .find(|f| f.id == id)
        .ok_or_else(|| anyhow::anyhow!("farm not found"))
}
pub fn rename(paths: &Paths, settings: &mut Settings, id: &str, name: String) -> Result<FarmState> {
    require_farm(paths, settings, id)?;
    settings.farms.entries.entry(id.into()).or_default().label = label(name)?;
    list(paths, settings)
}
pub fn select(paths: &Paths, settings: &mut Settings, id: &str) -> Result<FarmState> {
    ensure!(
        !require_farm(paths, settings, id)?.archived,
        "cannot select an archived farm"
    );
    settings.farms.selected = id.into();
    list(paths, settings)
}
pub fn archive(
    paths: &Paths,
    settings: &mut Settings,
    id: &str,
    archived: bool,
) -> Result<FarmState> {
    require_farm(paths, settings, id)?;
    ensure!(
        !archived || settings.farms.selected != id,
        "cannot archive the active farm"
    );
    settings
        .farms
        .entries
        .entry(id.into())
        .or_default()
        .archived = archived;
    list(paths, settings)
}

/// Resource-backed integration tests opt in to an explicit, shared table root.
#[cfg(all(test, unix))]
pub(crate) fn prepare_test_resources(paths: &Paths) {
    let root = std::env::var_os("HD_RESOURCES")
        .expect("set HD_RESOURCES to the resources directory generated by hd-dumper");
    let root = std::fs::canonicalize(root).expect("HD_RESOURCES must be an existing directory");
    std::fs::create_dir_all(paths.server_dir()).unwrap();
    std::os::unix::fs::symlink(root, paths.resources_dir()).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migration::migrate;

    #[cfg(unix)]
    #[test]
    #[ignore = "requires generated game resources via HD_RESOURCES"]
    fn migration_round_trips_and_refuses_unrelated_destination() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::paths::Paths::new(dir.path().join("files"), dir.path().join("cache"));
        prepare_test_resources(&paths);
        let mut settings = crate::settings::Settings::default();
        let before = create(&paths, &mut settings, "Original".into()).unwrap();
        settings.save(&paths.settings()).unwrap();
        let sqlite = paths.server_options().sqlite_file;
        std::fs::write(&sqlite, b"unrelated").unwrap();
        assert!(migrate(&paths, &mut settings, Storage::Sqlite).is_err());
        assert_eq!(std::fs::read(&sqlite).unwrap(), b"unrelated");
        assert_eq!(settings.server.storage, Storage::File);
        std::fs::remove_file(sqlite).unwrap();
        settings.snapshots.max_bytes = 1;
        assert!(migrate(&paths, &mut settings, Storage::Sqlite).is_err());
        assert_eq!(settings.server.storage, Storage::File);
        assert_eq!(
            list(&paths, &settings).unwrap().farms[0].id,
            before.selected
        );
        settings.snapshots.max_bytes = 256 * 1024 * 1024;
        settings.save(&paths.settings()).unwrap();
        migrate(&paths, &mut settings, Storage::Sqlite).unwrap();
        assert_eq!(
            list(&paths, &settings).unwrap().farms[0].id,
            before.selected
        );
        migrate(&paths, &mut settings, Storage::File).unwrap();
        assert_eq!(
            list(&paths, &settings).unwrap().farms[0].id,
            before.selected
        );
        assert_eq!(
            crate::settings::Settings::load(&paths.settings()).unwrap(),
            settings
        );
    }

    #[cfg(unix)]
    #[test]
    #[ignore = "requires generated game resources via HD_RESOURCES"]
    fn profiles_manage_real_server_farms() {
        let dir = tempfile::tempdir().unwrap();
        let paths = crate::paths::Paths::new(dir.path().join("files"), dir.path().join("cache"));
        prepare_test_resources(&paths);
        let mut settings = crate::settings::Settings::default();
        let empty = list(&paths, &settings).unwrap();
        assert_eq!(empty.selected, "1");
        assert!(empty.farms.is_empty());
        let first = create(&paths, &mut settings, "First".into()).unwrap();
        let id = first.selected.clone();
        let second = duplicate(&paths, &mut settings, &id, "Copy".into()).unwrap();
        assert_ne!(id, second.selected);
        assert_eq!(second.farms.len(), 2);
        assert!(archive(&paths, &mut settings, &second.selected, true).is_err());
        select(&paths, &mut settings, &id).unwrap();
        archive(&paths, &mut settings, &second.selected, true).unwrap();
        assert!(select(&paths, &mut settings, &second.selected).is_err());
    }
}
