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

/// State of a `PackageInstaller` session, as last reported by the system.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct InstallStatus {
    /// `pending`, `success`, `aborted` or `failure`.
    pub state: String,
    #[serde(default)]
    pub message: Option<String>,
}
