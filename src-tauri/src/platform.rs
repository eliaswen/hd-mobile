//! Device APIs behind a trait, so the app logic runs (and is tested) without
//! Android. [`Android`] forwards to the Kotlin plugin; [`Desktop`] answers
//! "Android only"; tests use their own mock.

use std::path::Path;

use anyhow::Result;
#[cfg(not(target_os = "android"))]
use anyhow::bail;
pub use tauri_plugin_hd_android::{DeviceInfo, InstallStatus, PackageInfo};

pub trait Platform: Send + Sync + 'static {
    fn is_android(&self) -> bool;
    /// The installed, single-file hd-mobile APK; split installs use full updates.
    fn installed_apk(&self) -> Result<Option<std::path::PathBuf>> {
        Ok(None)
    }
    /// `Build.SUPPORTED_ABIS`, most preferred first.
    fn supported_abis(&self) -> Result<Vec<String>>;
    /// The device's maker and system version.
    fn device_info(&self) -> Result<DeviceInfo>;
    fn package_info(&self, package: &str) -> Result<PackageInfo>;
    /// The provider's name for a picked `content://` document.
    fn display_name(&self, _uri: &str) -> Option<String> {
        None
    }
    fn can_install_packages(&self) -> Result<bool>;
    fn open_install_permission_settings(&self) -> Result<()>;
    /// Start a `PackageInstaller` session for `apk`; returns its id.
    fn begin_install(&self, apk: &Path) -> Result<i32>;
    fn install_status(&self, session: i32) -> Result<InstallStatus>;
    fn request_uninstall(&self, package: &str) -> Result<()>;
    /// Start the foreground service, or update its notification text.
    /// `channel` names the notification's category in Android's settings.
    fn start_service(&self, channel: &str, title: &str, text: &str) -> Result<()>;
    fn stop_service(&self) -> Result<()>;
    fn request_notification_permission(&self) -> Result<()>;
    /// Open `package`'s launcher activity.
    fn launch_app(&self, package: &str) -> Result<()>;
    /// Open an `https://` link in the browser.
    fn open_url(&self, url: &str) -> Result<()>;
}

#[cfg(not(target_os = "android"))]
use crate::message::Message::AndroidOnly;

/// Desktop builds (`tauri dev` for UI work): some calls are reproduced, others return clean errors.
#[cfg(not(target_os = "android"))]
pub struct Desktop;

#[cfg(not(target_os = "android"))]
use sysinfo::Product;

#[cfg(not(target_os = "android"))]
impl Platform for Desktop {
    fn is_android(&self) -> bool {
        false
    }
    fn supported_abis(&self) -> Result<Vec<String>> {
        bail!(AndroidOnly)
    }
    fn device_info(&self) -> Result<DeviceInfo> {
        Ok(DeviceInfo {
            manufacturer: Product::vendor_name().unwrap_or_else(|_| "unknown manufacturer".to_string()),
            brand: Product::family().unwrap_or_else(|_| "unknown brand".to_string()),
            sdk_int: -1,
            xiaomi_os: None,
            default_browser: get_default_browser(),
        })
    }
    fn package_info(&self, _: &str) -> Result<PackageInfo> {
        bail!(AndroidOnly)
    }
    fn can_install_packages(&self) -> Result<bool> {
        bail!(AndroidOnly)
    }
    fn open_install_permission_settings(&self) -> Result<()> {
        bail!(AndroidOnly)
    }
    fn begin_install(&self, _: &Path) -> Result<i32> {
        bail!(AndroidOnly)
    }
    fn install_status(&self, _: i32) -> Result<InstallStatus> {
        bail!(AndroidOnly)
    }
    fn request_uninstall(&self, _: &str) -> Result<()> {
        bail!(AndroidOnly)
    }
    fn start_service(&self, _: &str, _: &str, _: &str) -> Result<()> {
        bail!(AndroidOnly)
    }
    fn stop_service(&self) -> Result<()> {
        bail!(AndroidOnly)
    }
    fn request_notification_permission(&self) -> Result<()> {
        bail!(AndroidOnly)
    }
    fn launch_app(&self, _: &str) -> Result<()> {
        bail!(AndroidOnly)
    }
    fn open_url(&self, _: &str) -> Result<()> {
        bail!(AndroidOnly)
    }
}

#[cfg(target_os = "linux")]
fn get_default_browser() -> Option<String> {
    let output = std::process::Command::new("xdg-settings")
        .args(["get", "default-web-browser"])
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let browser = String::from_utf8(output.stdout).ok()?;
    let browser = browser.trim();

    (!browser.is_empty()).then(|| browser.to_owned())
}

#[cfg(target_os = "windows")]
fn get_default_browser() -> Option<String> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let key = hkcu.open_subkey(
        r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice"
    ).ok()?;

    key.get_value::<String, _>("ProgId").ok()
}

#[cfg(target_os = "macos")]
fn get_default_browser() -> Option<String> {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSBundle, NSString, NSURL};

    let url = NSURL::URLWithString(
        &NSString::from_str("https://example.com"),
    )?;

    let workspace = NSWorkspace::sharedWorkspace();
    let app_url = workspace.URLForApplicationToOpenURL(&url)?;
    let bundle = NSBundle::bundleWithURL(&app_url)?;

    bundle.bundleIdentifier().map(|id| id.to_string())
}

#[cfg(target_os = "android")]
pub use android::Android;

#[cfg(target_os = "android")]
mod android {
    use super::*;
    use anyhow::{Context, anyhow};
    use tauri::{AppHandle, Manager, Wry};
    use tauri_plugin_hd_android::HdAndroid;

    pub struct Android(pub AppHandle<Wry>);

    impl Android {
        fn plugin(&self) -> tauri::State<'_, HdAndroid<Wry>> {
            self.0.state::<HdAndroid<Wry>>()
        }
    }

    fn err(what: &str) -> impl FnOnce(tauri::plugin::mobile::PluginInvokeError) -> anyhow::Error {
        let what = what.to_string();
        move |e| anyhow!("{what}: {e}")
    }

    impl Platform for Android {
        fn is_android(&self) -> bool {
            true
        }
        fn installed_apk(&self) -> Result<Option<std::path::PathBuf>> {
            self.plugin().installed_apk().map(|p| p.map(Into::into)).map_err(err("reading this app's APK path"))
        }
        fn supported_abis(&self) -> Result<Vec<String>> {
            self.plugin().supported_abis().map_err(err("reading the device ABIs"))
        }
        fn device_info(&self) -> Result<DeviceInfo> {
            self.plugin().device_info().map_err(err("reading the device details"))
        }
        fn display_name(&self, uri: &str) -> Option<String> {
            match self.plugin().display_name(uri) {
                Ok(name) => name.filter(|n| !n.is_empty()),
                Err(e) => {
                    tracing::warn!(error = %e, "reading the picked file's name");
                    None
                }
            }
        }
        fn package_info(&self, package: &str) -> Result<PackageInfo> {
            self.plugin()
                .package_info(package)
                .map_err(err("reading the installed game's details"))
        }
        fn can_install_packages(&self) -> Result<bool> {
            self.plugin()
                .can_install_packages()
                .map_err(err("checking the install permission"))
        }
        fn open_install_permission_settings(&self) -> Result<()> {
            self.plugin()
                .open_install_permission_settings()
                .map_err(err("opening the install permission screen"))
        }
        fn begin_install(&self, apk: &Path) -> Result<i32> {
            let path = apk.to_str().context("the APK path is not valid UTF-8")?;
            self.plugin()
                .begin_install(path)
                .map_err(err("starting the installer"))
        }
        fn install_status(&self, session: i32) -> Result<InstallStatus> {
            self.plugin()
                .install_status(session)
                .map_err(err("reading the install result"))
        }
        fn request_uninstall(&self, package: &str) -> Result<()> {
            self.plugin()
                .request_uninstall(package)
                .map_err(err("opening the uninstall dialog"))
        }
        fn start_service(&self, channel: &str, title: &str, text: &str) -> Result<()> {
            self.plugin()
                .start_service(channel, title, text)
                .map_err(err("starting the foreground service"))
        }
        fn stop_service(&self) -> Result<()> {
            self.plugin()
                .stop_service()
                .map_err(err("stopping the foreground service"))
        }
        fn request_notification_permission(&self) -> Result<()> {
            self.plugin()
                .request_notification_permission()
                .map_err(err("asking for the notification permission"))
        }
        fn launch_app(&self, package: &str) -> Result<()> {
            self.plugin().launch_app(package).map_err(err("opening the game"))
        }
        fn open_url(&self, url: &str) -> Result<()> {
            self.plugin().open_url(url).map_err(err("opening the link"))
        }
    }
}

#[cfg(test)]
pub mod mock {
    //! A scriptable [`Platform`] for tests.
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct Mock {
        pub abis: Vec<String>,
        pub package: Mutex<Option<PackageInfo>>,
        /// The only name `package` is installed under; `None` is any.
        pub package_name: Option<&'static str>,
        pub can_install: Mutex<bool>,
        /// Statuses returned by successive `install_status` calls; the last repeats.
        pub install_statuses: Mutex<Vec<InstallStatus>>,
        pub calls: Mutex<Vec<String>>,
    }

    impl Mock {
        fn call(&self, name: impl Into<String>) {
            self.calls.lock().unwrap().push(name.into());
        }
        pub fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }
    }

    impl Platform for Mock {
        fn is_android(&self) -> bool {
            true
        }
        fn supported_abis(&self) -> Result<Vec<String>> {
            Ok(self.abis.clone())
        }
        fn device_info(&self) -> Result<DeviceInfo> {
            Ok(DeviceInfo::default())
        }
        fn package_info(&self, name: &str) -> Result<PackageInfo> {
            let package = self.package.lock().unwrap().clone();
            Ok(package.filter(|_| self.package_name.is_none_or(|n| n == name)).unwrap_or(PackageInfo {
                installed: false,
                version_name: None,
                version_code: None,
                certificates: vec![],
            }))
        }
        fn can_install_packages(&self) -> Result<bool> {
            Ok(*self.can_install.lock().unwrap())
        }
        fn open_install_permission_settings(&self) -> Result<()> {
            self.call("open_install_permission_settings");
            Ok(())
        }
        fn begin_install(&self, apk: &Path) -> Result<i32> {
            self.call(format!("begin_install {}", apk.display()));
            Ok(7)
        }
        fn install_status(&self, _: i32) -> Result<InstallStatus> {
            let mut statuses = self.install_statuses.lock().unwrap();
            if statuses.len() > 1 {
                Ok(statuses.remove(0))
            } else {
                statuses
                    .first()
                    .cloned()
                    .ok_or_else(|| anyhow::anyhow!("no status scripted"))
            }
        }
        fn request_uninstall(&self, package: &str) -> Result<()> {
            self.call(format!("request_uninstall {package}"));
            Ok(())
        }
        fn start_service(&self, _: &str, _: &str, text: &str) -> Result<()> {
            self.call(format!("start_service {text}"));
            Ok(())
        }
        fn stop_service(&self) -> Result<()> {
            self.call("stop_service");
            Ok(())
        }
        fn request_notification_permission(&self) -> Result<()> {
            self.call("request_notification_permission");
            Ok(())
        }
        fn launch_app(&self, package: &str) -> Result<()> {
            self.call(format!("launch_app {package}"));
            Ok(())
        }
        fn open_url(&self, url: &str) -> Result<()> {
            self.call(format!("open_url {url}"));
            Ok(())
        }
    }
}
