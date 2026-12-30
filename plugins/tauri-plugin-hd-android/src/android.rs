use serde::{Deserialize, Serialize};
use tauri::Runtime;
use tauri::plugin::PluginHandle;

use crate::{DeviceInfo, InstallStatus, PackageInfo};

/// Handle to the Kotlin plugin, managed by the app on Android.
pub struct HdAndroid<R: Runtime>(pub(crate) PluginHandle<R>);

type Result<T> = std::result::Result<T, tauri::plugin::mobile::PluginInvokeError>;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PackageArgs<'a> {
    package_name: &'a str,
}

#[derive(Serialize)]
struct PathArgs<'a> {
    path: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SessionArgs {
    session_id: i32,
}

#[derive(Serialize)]
struct ServiceArgs<'a> {
    channel: &'a str,
    title: &'a str,
    text: &'a str,
}

#[derive(Serialize)]
struct Empty {}

#[derive(Serialize)]
struct UriArgs<'a> {
    uri: &'a str,
}

#[derive(Deserialize)]
struct Name {
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct Abis {
    abis: Vec<String>,
}

#[derive(Deserialize)]
struct Allowed {
    allowed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    session_id: i32,
}

/// The answer of a command that resolves with no value (`null`).
type Ignored = serde::de::IgnoredAny;

impl<R: Runtime> HdAndroid<R> {
    pub fn installed_apk(&self) -> Result<Option<String>> {
        Ok(self.0.run_mobile_plugin::<Name>("installedApk", Empty {})?.name)
    }

    /// `Build.SUPPORTED_ABIS`, most preferred first.
    pub fn supported_abis(&self) -> Result<Vec<String>> {
        Ok(self.0.run_mobile_plugin::<Abis>("supportedAbis", Empty {})?.abis)
    }

    /// The device's maker and system, for the setup illustrations.
    pub fn device_info(&self) -> Result<DeviceInfo> {
        self.0.run_mobile_plugin("deviceInfo", Empty {})
    }

    /// The display name of a picked `content://` document, if the provider has one.
    pub fn display_name(&self, uri: &str) -> Result<Option<String>> {
        Ok(self.0.run_mobile_plugin::<Name>("displayName", UriArgs { uri })?.name)
    }

    pub fn package_info(&self, package_name: &str) -> Result<PackageInfo> {
        self.0
            .run_mobile_plugin("packageInfo", PackageArgs { package_name })
    }

    /// Whether this app may install packages ("install unknown apps").
    pub fn can_install_packages(&self) -> Result<bool> {
        Ok(self
            .0
            .run_mobile_plugin::<Allowed>("canInstallPackages", Empty {})?
            .allowed)
    }

    /// Open the system "install unknown apps" screen for this app.
    pub fn open_install_permission_settings(&self) -> Result<()> {
        self.0
            .run_mobile_plugin::<Ignored>("openInstallPermissionSettings", Empty {})
            .map(|_| ())
    }

    /// Write `path` into a new `PackageInstaller` session and commit it.
    /// Returns the session id to poll with [`Self::install_status`].
    pub fn begin_install(&self, path: &str) -> Result<i32> {
        Ok(self
            .0
            .run_mobile_plugin::<Session>("beginInstall", PathArgs { path })?
            .session_id)
    }

    pub fn install_status(&self, session_id: i32) -> Result<InstallStatus> {
        self.0
            .run_mobile_plugin("installStatus", SessionArgs { session_id })
    }

    /// Show the system uninstall dialog for `package_name`.
    pub fn request_uninstall(&self, package_name: &str) -> Result<()> {
        self.0
            .run_mobile_plugin::<Ignored>("requestUninstall", PackageArgs { package_name })
            .map(|_| ())
    }

    /// Start the foreground service, or update its notification.
    pub fn start_service(&self, channel: &str, title: &str, text: &str) -> Result<()> {
        self.0
            .run_mobile_plugin::<Ignored>("startService", ServiceArgs { channel, title, text })
            .map(|_| ())
    }

    pub fn stop_service(&self) -> Result<()> {
        self.0
            .run_mobile_plugin::<Ignored>("stopService", Empty {})
            .map(|_| ())
    }

    /// Ask for the notification permission (Android 13+); a no-op before.
    pub fn request_notification_permission(&self) -> Result<()> {
        self.0
            .run_mobile_plugin::<Ignored>("requestNotificationPermission", Empty {})
            .map(|_| ())
    }

    /// Open `package_name`'s launcher activity.
    pub fn launch_app(&self, package_name: &str) -> Result<()> {
        self.0
            .run_mobile_plugin::<Ignored>("launchApp", PackageArgs { package_name })
            .map(|_| ())
    }

    /// Open `uri` with whatever app handles it (the browser for a web link).
    pub fn open_url(&self, uri: &str) -> Result<()> {
        self.0
            .run_mobile_plugin::<Ignored>("openUrl", UriArgs { uri })
            .map(|_| ())
    }
}
