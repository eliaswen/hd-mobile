use serde::{Deserialize, Serialize};

/// What the package manager knows about an installed package.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PackageInfo {
    pub installed: bool,
    #[serde(default)]
    pub version_name: Option<String>,
    #[serde(default)]
    pub version_code: Option<i64>,
    /// SHA-256 (lowercase hex) of every signing certificate.
    #[serde(default)]
    pub certificates: Vec<String>,
}

/// Who made the device and which system it runs, to pick matching
/// illustrations of the system screens.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// `Build.MANUFACTURER`, e.g. `samsung`, `Xiaomi`, `Google`.
    pub manufacturer: String,
    /// `Build.BRAND`, e.g. `redmi`, `poco`, `oneplus`.
    pub brand: String,
    /// `Build.VERSION.SDK_INT`.
    pub sdk_int: i32,
    /// Set on Xiaomi devices: the MIUI or HyperOS version, if any.
    #[serde(default)]
    pub xiaomi_os: Option<String>,
    /// The package that opens web links by default, if the user picked one.
    #[serde(default)]
    pub default_browser: Option<String>,
}

/// State of a `PackageInstaller` session, as last reported by the system.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InstallStatus {
    /// `pending`, `success`, `aborted` or `failure`.
    pub state: String,
    #[serde(default)]
    pub message: Option<String>,
}
