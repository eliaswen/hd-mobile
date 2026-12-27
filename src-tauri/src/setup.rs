//! The setup wizard as data: what each step recorded, which step comes next,
//! and how a picked APK and the installed game are classified. Everything
//! here is pure; the runners that do the work live in `steps`.

use serde::{Deserialize, Serialize};

/// The patched game's own package and app name, so it installs next to the
/// original. The plugin's manifest lists the package under `<queries>`.
pub const GAME_PACKAGE: &str = "com.supercell.hayday.v1_43_150";
pub const GAME_LABEL: &str = "Hay Day 1.43.150";

/// Hay Day's original package name, which games patched before hd-patcher
/// 0.3.0 kept.
pub const ORIGINAL_PACKAGE: &str = "com.supercell.hayday";

fn original_package() -> String {
    ORIGINAL_PACKAGE.into()
}

/// SHA-256 of the certificate Supercell signs the Hay Day APK with.
pub const ORIGINAL_CERTIFICATE: &str =
    "2265e9019d3e0afc1a05531d14f4ff5346a323f7edd1f7221671b764c0cc1bab";

/// Fixed connection settings the game is patched with; see the README.
pub const GAME_HOST: &str = "127.0.0.1";
pub const GAME_PORT: u16 = 9339;
pub const HTTP_PORT: u16 = 8080;
pub const BOOTSTRAP_URL: &str = "http://127.0.0.1:8080";
pub const ASSET_URL: &str = "http://game-assets.haydaygame.com/";

/// A wizard step, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    Pick,
    Resources,
    Patch,
    Install,
    Done,
}

/// The APK copied into the cache for the steps that read it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PickedApk {
    pub file_name: String,
    pub size: u64,
    /// ABIs of the APK's supported `libg.so` builds.
    pub abis: Vec<String>,
    pub picked_at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourcesRecord {
    /// The hd-mobile version that made them. Older records have none.
    #[serde(default)]
    pub app_version: String,
    pub dumper_version: String,
    pub apk_sha256: String,
    pub files: usize,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchRecord {
    /// The hd-mobile version that patched the game. Older records have none.
    #[serde(default)]
    pub app_version: String,
    pub patcher_version: String,
    pub certificate_sha256: String,
    /// The server public key the game was patched with, hex.
    pub server_key: String,
    pub abis: Vec<String>,
    /// The patched game's package name. Older records have none.
    #[serde(default = "original_package")]
    pub package: String,
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRecord {
    pub patcher_version: String,
    pub certificate_sha256: String,
    pub at: u64,
}

/// What each finished step recorded. Stored in `settings.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SetupRecords {
    pub apk: Option<PickedApk>,
    pub resources: Option<ResourcesRecord>,
    pub patch: Option<PatchRecord>,
    pub install: Option<InstallRecord>,
}

/// The versions of this build that setup's results depend on.
#[derive(Debug, Clone, Copy)]
pub struct Build {
    pub app: &'static str,
    pub dumper: &'static str,
    pub patcher: &'static str,
}

/// Facts about files on disk that the records alone cannot tell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Files {
    pub picked_apk: bool,
    pub patched_apk: bool,
    pub resources: bool,
    /// The game's own files, which older versions did not dump.
    pub client_assets: bool,
}

impl SetupRecords {
    /// The step to show next.
    ///
    /// Resources and patching both read the picked APK, so a missing one is
    /// asked for first. A patch whose APK is gone before it was installed
    /// has to be redone, and so does everything another build made.
    pub fn next_step(&self, files: Files, build: &Build) -> Step {
        let outdated = self.outdated(build);
        let has_apk = self.apk.is_some() && files.picked_apk;
        let needs_resources = self.resources.is_none() || outdated.resources || !files.resources;
        let needs_install = self.install.is_none();
        let needs_patch = self.patch.is_none() || outdated.patch || (needs_install && !files.patched_apk);
        if needs_resources || needs_patch {
            if !has_apk {
                Step::Pick
            } else if needs_resources {
                Step::Resources
            } else {
                Step::Patch
            }
        } else if needs_install {
            Step::Install
        } else {
            Step::Done
        }
    }

    /// The package the patched game is, or will be, installed as.
    pub fn game_package(&self) -> &str {
        self.patch.as_ref().map_or(GAME_PACKAGE, |p| &p.package)
    }

    pub fn picked(&mut self, apk: PickedApk) {
        self.apk = Some(apk);
    }

    pub fn resources_done(&mut self, record: ResourcesRecord) {
        self.resources = Some(record);
    }

    /// A new patch has to be installed again.
    pub fn patched(&mut self, record: PatchRecord) {
        self.patch = Some(record);
        self.install = None;
    }

    pub fn installed(&mut self, record: InstallRecord) {
        self.install = Some(record);
    }

    /// Forget a step's result so the wizard runs it again.
    pub fn redo(&mut self, step: Step) {
        match step {
            Step::Pick => self.apk = None,
            Step::Resources => self.resources = None,
            Step::Patch => {
                self.patch = None;
                self.install = None;
            }
            Step::Install => self.install = None,
            Step::Done => {}
        }
    }

    /// Steps last run by another version of hd-mobile, or of the tool. They
    /// have to run again: the server only accepts games patched by this build.
    pub fn outdated(&self, build: &Build) -> Outdated {
        Outdated {
            resources: self
                .resources
                .as_ref()
                .is_some_and(|r| r.app_version != build.app || r.dumper_version != build.dumper),
            patch: self
                .patch
                .as_ref()
                .is_some_and(|p| p.app_version != build.app || p.patcher_version != build.patcher),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outdated {
    pub resources: bool,
    pub patch: bool,
}

/// `Abi` as Android names it.
pub fn abi_name(abi: hd_patcher::Abi) -> &'static str {
    match abi {
        hd_patcher::Abi::Arm64 => "arm64-v8a",
        hd_patcher::Abi::X86 => "x86",
        hd_patcher::Abi::ArmV7 => "armeabi-v7a",
    }
}

/// What the picked APK is, from `hd_patcher::inspect`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ApkVerdict {
    /// Not an APK, or no game library in it.
    NotHayDay { reason: String },
    /// Hay Day, but not version 1.43.150 (build 1598).
    Unsupported { libraries: Vec<String> },
    /// Supported, but for none of this device's ABIs.
    NoDeviceAbi {
        apk_abis: Vec<String>,
        device_abis: Vec<String>,
    },
    Supported { abis: Vec<String> },
}

pub fn classify_apk(
    inspection: Result<hd_patcher::Inspection, String>,
    device_abis: &[String],
) -> ApkVerdict {
    let inspection = match inspection {
        Ok(inspection) => inspection,
        Err(reason) => return ApkVerdict::NotHayDay { reason },
    };
    if inspection.libraries.is_empty() {
        return ApkVerdict::NotHayDay {
            reason: "the APK contains no lib/<abi>/libg.so".into(),
        };
    }
    if !inspection.is_patchable() {
        return ApkVerdict::Unsupported {
            libraries: inspection
                .libraries
                .iter()
                .map(|l| {
                    let state = if l.supported { "supported" } else { "unknown build" };
                    format!("{} ({state})", l.entry)
                })
                .collect(),
        };
    }
    let apk_abis: Vec<String> = inspection
        .libraries
        .iter()
        .filter_map(|l| l.abi.map(abi_name))
        .map(str::to_string)
        .collect();
    let usable: Vec<String> = apk_abis
        .iter()
        .filter(|abi| device_abis.iter().any(|d| d == *abi))
        .cloned()
        .collect();
    if usable.is_empty() {
        ApkVerdict::NoDeviceAbi {
            apk_abis,
            device_abis: device_abis.to_vec(),
        }
    } else {
        ApkVerdict::Supported { abis: usable }
    }
}

/// Which Hay Day is installed, by its signing certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GameStatus {
    Missing,
    /// Signed by this app's key.
    Patched,
    /// Signed by Supercell.
    Original,
    /// Signed by someone else, e.g. hd-patcher on a computer.
    Foreign,
}

pub fn classify_game(
    installed: bool,
    certificates: &[String],
    own_certificate: Option<&str>,
) -> GameStatus {
    let has = |cert: &str| certificates.iter().any(|c| c.eq_ignore_ascii_case(cert));
    if !installed {
        GameStatus::Missing
    } else if own_certificate.is_some_and(has) {
        GameStatus::Patched
    } else if has(ORIGINAL_CERTIFICATE) {
        GameStatus::Original
    } else {
        GameStatus::Foreign
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hd_patcher::{Abi, Inspection, Library};

    const BUILD: Build = Build { app: "1", dumper: "1", patcher: "1" };

    fn apk() -> PickedApk {
        PickedApk {
            file_name: "hayday.apk".into(),
            size: 1,
            abis: vec!["x86".into()],
            picked_at: 0,
        }
    }
    fn resources(version: &str) -> ResourcesRecord {
        ResourcesRecord {
            app_version: BUILD.app.into(),
            dumper_version: version.into(),
            apk_sha256: "a".into(),
            files: 1,
            at: 0,
        }
    }
    fn patch(version: &str) -> PatchRecord {
        PatchRecord {
            app_version: BUILD.app.into(),
            patcher_version: version.into(),
            certificate_sha256: "c".into(),
            server_key: "k".into(),
            abis: vec!["x86".into()],
            package: GAME_PACKAGE.into(),
            at: 0,
        }
    }
    fn install() -> InstallRecord {
        InstallRecord {
            patcher_version: "1".into(),
            certificate_sha256: "c".into(),
            at: 0,
        }
    }
    const ALL: Files = Files {
        picked_apk: true,
        patched_apk: true,
        resources: true,
        client_assets: true,
    };

    #[test]
    fn fresh_setup_walks_every_step() {
        let mut r = SetupRecords::default();
        let mut files = Files::default();
        assert_eq!(r.next_step(files, &BUILD), Step::Pick);

        r.picked(apk());
        files.picked_apk = true;
        assert_eq!(r.next_step(files, &BUILD), Step::Resources);

        r.resources_done(resources("1"));
        files.resources = true;
        assert_eq!(r.next_step(files, &BUILD), Step::Patch);

        r.patched(patch("1"));
        files.patched_apk = true;
        assert_eq!(r.next_step(files, &BUILD), Step::Install);

        r.installed(install());
        assert_eq!(r.next_step(files, &BUILD), Step::Done);

        files.patched_apk = false;
        assert_eq!(r.next_step(files, &BUILD), Step::Done);

        // The picked APK stays for the next update, until the cache is cleared.
        let new = Build { app: "2", ..BUILD };
        assert_eq!(r.next_step(files, &new), Step::Resources);
        files.picked_apk = false;
        assert_eq!(r.next_step(files, &BUILD), Step::Done);
        assert_eq!(r.next_step(files, &new), Step::Pick);
    }

    #[test]
    fn steps_resume_from_records() {
        let r = SetupRecords {
            apk: Some(apk()),
            resources: Some(resources("1")),
            ..Default::default()
        };
        assert_eq!(r.next_step(ALL, &BUILD), Step::Patch);
    }

    #[test]
    fn a_vanished_cached_apk_is_asked_for_again() {
        let r = SetupRecords {
            apk: Some(apk()),
            ..Default::default()
        };
        let files = Files {
            picked_apk: false,
            ..ALL
        };
        assert_eq!(r.next_step(files, &BUILD), Step::Pick);
    }

    #[test]
    fn missing_resources_on_disk_are_regenerated() {
        let r = SetupRecords {
            apk: None,
            resources: Some(resources("1")),
            patch: Some(patch("1")),
            install: Some(install()),
        };
        let files = Files {
            resources: false,
            ..Files::default()
        };
        assert_eq!(r.next_step(files, &BUILD), Step::Pick);
        let files = Files {
            resources: false,
            picked_apk: true,
            ..Files::default()
        };
        let mut r = r;
        r.picked(apk());
        assert_eq!(r.next_step(files, &BUILD), Step::Resources);
    }

    #[test]
    fn a_lost_patched_apk_before_install_means_patching_again() {
        let r = SetupRecords {
            apk: Some(apk()),
            resources: Some(resources("1")),
            patch: Some(patch("1")),
            install: None,
        };
        let files = Files {
            patched_apk: false,
            ..ALL
        };
        assert_eq!(r.next_step(files, &BUILD), Step::Patch);
    }

    #[test]
    fn redo_patch_also_needs_install() {
        let mut r = SetupRecords {
            apk: None,
            resources: Some(resources("1")),
            patch: Some(patch("1")),
            install: Some(install()),
        };
        r.redo(Step::Patch);
        assert_eq!(r.patch, None);
        assert_eq!(r.install, None);
        assert_eq!(r.resources, Some(resources("1")));
        assert_eq!(r.next_step(Files::default(), &BUILD), Step::Pick);
    }

    #[test]
    fn a_game_patched_before_the_rename_keeps_its_package() {
        let old = r#"{"patcherVersion":"0.2.0","certificateSha256":"c","serverKey":"k","abis":["x86"],"at":0}"#;
        let mut r = SetupRecords {
            patch: Some(serde_json::from_str(old).unwrap()),
            install: Some(install()),
            ..Default::default()
        };
        assert_eq!(r.game_package(), ORIGINAL_PACKAGE);
        r.redo(Step::Patch);
        assert_eq!(r.game_package(), GAME_PACKAGE);
        r.patched(patch("0.3.0"));
        assert_eq!(r.game_package(), GAME_PACKAGE);
    }

    #[test]
    fn redo_resources_keeps_the_install() {
        let mut r = SetupRecords {
            apk: Some(apk()),
            resources: Some(resources("1")),
            patch: Some(patch("1")),
            install: Some(install()),
        };
        r.redo(Step::Resources);
        assert_eq!(r.next_step(ALL, &BUILD), Step::Resources);
        r.resources_done(resources("1"));
        assert_eq!(r.next_step(ALL, &BUILD), Step::Done);
    }

    #[test]
    fn patching_clears_a_previous_install() {
        let mut r = SetupRecords {
            install: Some(install()),
            ..Default::default()
        };
        r.patched(patch("2"));
        assert_eq!(r.install, None);
    }

    fn finished() -> SetupRecords {
        SetupRecords {
            apk: None,
            resources: Some(resources("1")),
            patch: Some(patch("1")),
            install: Some(install()),
        }
    }

    #[test]
    fn an_app_update_means_dumping_and_patching_again() {
        let mut r = finished();
        assert_eq!(r.outdated(&BUILD), Outdated::default());
        assert_eq!(r.next_step(ALL, &BUILD), Step::Done);

        // The tools stay the same; only hd-mobile is newer.
        let new = Build { app: "2", ..BUILD };
        assert_eq!(r.outdated(&new), Outdated { resources: true, patch: true });
        assert_eq!(r.next_step(ALL, &new), Step::Pick);
        assert_eq!(r.game_package(), GAME_PACKAGE);

        r.picked(apk());
        assert_eq!(r.next_step(ALL, &new), Step::Resources);
        r.resources_done(ResourcesRecord { app_version: "2".into(), ..resources("1") });
        assert_eq!(r.next_step(ALL, &new), Step::Patch);
        r.patched(PatchRecord { app_version: "2".into(), ..patch("1") });
        assert_eq!(r.next_step(ALL, &new), Step::Install);
        r.installed(install());
        assert_eq!(r.next_step(ALL, &new), Step::Done);
    }

    #[test]
    fn records_without_an_app_version_are_outdated() {
        let mut value = serde_json::to_value(finished()).unwrap();
        for record in ["resources", "patch"] {
            value[record].as_object_mut().unwrap().remove("appVersion").unwrap();
        }
        let r: SetupRecords = serde_json::from_value(value).unwrap();
        assert_eq!(r.outdated(&BUILD), Outdated { resources: true, patch: true });
    }

    #[test]
    fn another_tool_version_is_outdated() {
        let r = finished();
        let dumper = Build { dumper: "2", ..BUILD };
        assert_eq!(r.outdated(&dumper), Outdated { resources: true, patch: false });
        let patcher = Build { patcher: "2", ..BUILD };
        assert_eq!(r.outdated(&patcher), Outdated { resources: false, patch: true });
        assert_eq!(SetupRecords::default().outdated(&BUILD), Outdated::default());
    }

    fn lib(entry: &str, abi: Option<Abi>, supported: bool) -> Library {
        Library {
            entry: entry.into(),
            abi,
            sha256: "00".into(),
            supported,
        }
    }
    fn inspection(libraries: Vec<Library>) -> Result<Inspection, String> {
        Ok(Inspection {
            min_sdk: 21,
            libraries,
        })
    }
    fn abis(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn apk_classification() {
        assert!(matches!(
            classify_apk(Err("not a zip".into()), &abis(&["x86"])),
            ApkVerdict::NotHayDay { .. }
        ));
        assert!(matches!(
            classify_apk(inspection(vec![]), &abis(&["x86"])),
            ApkVerdict::NotHayDay { .. }
        ));
        assert!(matches!(
            classify_apk(
                inspection(vec![lib("lib/x86/libg.so", Some(Abi::X86), false)]),
                &abis(&["x86"])
            ),
            ApkVerdict::Unsupported { .. }
        ));
        let armv7 = |supported| inspection(vec![lib("lib/armeabi-v7a/libg.so", Some(Abi::ArmV7), supported)]);
        // 32-bit ARM devices, and 64-bit ones that also run 32-bit apps.
        for device in [&["armeabi-v7a", "armeabi"][..], &["arm64-v8a", "armeabi-v7a"]] {
            assert_eq!(
                classify_apk(armv7(true), &abis(device)),
                ApkVerdict::Supported {
                    abis: abis(&["armeabi-v7a"])
                }
            );
        }
        assert!(matches!(
            classify_apk(armv7(true), &abis(&["arm64-v8a"])),
            ApkVerdict::NoDeviceAbi { .. }
        ));
        assert!(matches!(
            classify_apk(armv7(false), &abis(&["armeabi-v7a"])),
            ApkVerdict::Unsupported { .. }
        ));
        assert!(matches!(
            classify_apk(
                inspection(vec![
                    lib("lib/arm64-v8a/libg.so", Some(Abi::Arm64), true),
                    lib("lib/armeabi-v7a/libg.so", Some(Abi::ArmV7), false)
                ]),
                &abis(&["arm64-v8a"])
            ),
            ApkVerdict::Unsupported { .. }
        ));
        assert_eq!(
            classify_apk(
                inspection(vec![lib("lib/arm64-v8a/libg.so", Some(Abi::Arm64), true)]),
                &abis(&["x86_64", "x86"])
            ),
            ApkVerdict::NoDeviceAbi {
                apk_abis: abis(&["arm64-v8a"]),
                device_abis: abis(&["x86_64", "x86"])
            }
        );
        // An x86_64 device that also lists x86 runs the x86 build.
        assert_eq!(
            classify_apk(
                inspection(vec![lib("lib/x86/libg.so", Some(Abi::X86), true)]),
                &abis(&["x86_64", "x86"])
            ),
            ApkVerdict::Supported {
                abis: abis(&["x86"])
            }
        );
    }

    #[test]
    fn game_classification() {
        let own = Some("abcd");
        assert_eq!(classify_game(false, &[], own), GameStatus::Missing);
        assert_eq!(
            classify_game(true, &abis(&["ABCD"]), own),
            GameStatus::Patched
        );
        assert_eq!(
            classify_game(true, &abis(&[ORIGINAL_CERTIFICATE]), own),
            GameStatus::Original
        );
        assert_eq!(classify_game(true, &abis(&["ffff"]), own), GameStatus::Foreign);
        assert_eq!(classify_game(true, &abis(&["abcd"]), None), GameStatus::Foreign);
    }
}
