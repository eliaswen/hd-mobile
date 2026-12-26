//! Updates of hd-mobile itself: asks GitHub for the latest release, and
//! downloads its APK for the system installer. Android only installs it over
//! this app when both are signed with the same key.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::paths::Paths;
use crate::steps::Forward;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_URL: &str = "https://api.github.com/repos/eliaswen/hd-mobile/releases/latest";

/// Give up on a download that delivers nothing for this long.
const STALL: Duration = Duration::from_secs(30);

/// A published release that is newer than this build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Release {
    pub version: String,
    /// The release's page on GitHub.
    pub url: String,
    /// `None` when the release has no APK this app can verify; it can then
    /// only be opened on GitHub.
    pub apk: Option<Apk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Apk {
    #[serde(skip)]
    pub url: String,
    pub size: u64,
    /// Lowercase hex.
    #[serde(skip)]
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UpdateOutcome {
    /// "Install unknown apps" is off for this app.
    NeedsPermission,
    /// Rarely seen: Android closes the app to replace it.
    Installed,
    Cancelled,
    Failed { message: String },
}

#[derive(Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[derive(Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    /// `sha256:<hex>`.
    #[serde(default)]
    digest: Option<String>,
}

/// `x.y.z`, the only form releases use (see the CI workflow).
fn parse_version(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.split('.').map(|p| p.parse().ok());
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

/// The release in GitHub's answer, if it is newer than `current`.
fn newer_release(json: &str, current: &str) -> Result<Option<Release>> {
    let release: GithubRelease = serde_json::from_str(json).context("GitHub's answer was not understood")?;
    let latest = parse_version(&release.tag_name)
        .with_context(|| format!("the latest release has an unknown version: {}", release.tag_name))?;
    let current = parse_version(current).with_context(|| format!("this build has an unknown version: {current}"))?;
    if latest <= current {
        return Ok(None);
    }
    let name = format!("hd-mobile-{}.apk", release.tag_name);
    let apk = release.assets.into_iter().find(|a| a.name == name).and_then(|asset| {
        let sha256 = asset.digest?.strip_prefix("sha256:")?.to_ascii_lowercase();
        Some(Apk {
            url: asset.browser_download_url,
            size: asset.size,
            sha256,
        })
    });
    Ok(Some(Release {
        version: release.tag_name,
        url: release.html_url,
        apk,
    }))
}

fn agent() -> ureq::Agent {
    // Deprecated only for its lack of post-quantum key exchange. hd-server
    // uses it too; the alternative adds a second crypto library to the APK.
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(provider))
        .build();
    ureq::Agent::config_builder()
        .https_only(true)
        .user_agent(concat!("hd-mobile/", env!("CARGO_PKG_VERSION")))
        .timeout_resolve(Some(Duration::from_secs(15)))
        .timeout_connect(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        // For the whole body: `save` notices a stalled download much sooner.
        .timeout_recv_body(Some(Duration::from_secs(60 * 60)))
        .tls_config(tls)
        .build()
        .new_agent()
}

/// Ask GitHub for the latest release. `None` when this build is up to date.
pub fn check() -> Result<Option<Release>> {
    let mut response = agent()
        .get(LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .call()
        .context("Could not reach GitHub to check for updates")?;
    let json = response.body_mut().read_to_string().context("Could not read GitHub's answer")?;
    newer_release(&json, CURRENT_VERSION)
}

/// Download `apk` to [`Paths::update_apk`] and verify it. A verified file from
/// an earlier try is used again. False when `cancel` was set.
pub fn download(paths: &Paths, apk: &Apk, cancel: &AtomicBool, progress: &mut Forward) -> Result<bool> {
    let dest = paths.update_apk();
    if file_sha256(&dest).is_ok_and(|sum| sum == apk.sha256) {
        return Ok(true);
    }
    progress.message("Downloading the update");
    let response = agent().get(&apk.url).call().context("Could not download the update")?;
    let done = save(&read_ahead(response.into_body().into_reader()), apk, &dest, cancel, STALL, progress)?;
    if done {
        progress.message("Download verified");
    }
    Ok(done)
}

type Chunk = std::io::Result<Vec<u8>>;

/// Read `source` on its own thread, so waiting for the network never blocks
/// cancelling. The thread ends with the source or once the receiver is gone.
fn read_ahead(mut source: impl Read + Send + 'static) -> Receiver<Chunk> {
    let (sender, receiver) = sync_channel(4);
    std::thread::spawn(move || {
        loop {
            let mut buf = vec![0u8; 256 << 10];
            let chunk = match source.read(&mut buf) {
                Ok(0) => return,
                Ok(n) => {
                    buf.truncate(n);
                    Ok(buf)
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => Err(e),
            };
            let failed = chunk.is_err();
            if sender.send(chunk).is_err() || failed {
                return;
            }
        }
    });
    receiver
}

/// Write the chunks to `dest`, which only appears once size and checksum
/// match. False when `cancel` was set.
fn save(
    chunks: &Receiver<Chunk>,
    apk: &Apk,
    dest: &Path,
    cancel: &AtomicBool,
    stall: Duration,
    progress: &mut Forward,
) -> Result<bool> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let partial = dest.with_extension("partial");
    let result = (|| -> Result<bool> {
        let mut out = std::fs::File::create(&partial).with_context(|| format!("creating {}", partial.display()))?;
        let mut hash = Sha256::new();
        let mut received: u64 = 0;
        let mut last = Instant::now();
        loop {
            if cancel.load(Ordering::SeqCst) {
                return Ok(false);
            }
            let chunk = match chunks.recv_timeout(Duration::from_millis(200).min(stall)) {
                Ok(chunk) => chunk.context("The download was interrupted")?,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) if last.elapsed() >= stall => {
                    bail!("The download stalled. Check your connection and try again.")
                }
                Err(RecvTimeoutError::Timeout) => continue,
            };
            last = Instant::now();
            received += chunk.len() as u64;
            if received > apk.size {
                bail!("The download is larger than the release says.");
            }
            hash.update(&chunk);
            out.write_all(&chunk).context("writing the update")?;
            progress.entry(received as usize, apk.size as usize, "");
        }
        if received != apk.size || crate::server::hex(&hash.finalize()) != apk.sha256 {
            bail!("The download is damaged: it does not match the release's checksum. Try again.");
        }
        out.sync_all()?;
        Ok(true)
    })();
    if matches!(result, Ok(true)) {
        std::fs::rename(&partial, dest).with_context(|| format!("replacing {}", dest.display()))?;
    } else {
        let _ = std::fs::remove_file(&partial);
    }
    result
}

fn file_sha256(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match file.read(&mut buf).map_err(|e| anyhow!("reading {}: {e}", path.display()))? {
            0 => return Ok(crate::server::hex(&hash.finalize())),
            n => hash.update(&buf[..n]),
        }
    }
}

/// Delete a downloaded update. Called at start: it is installed or abandoned.
pub fn clean(paths: &Paths) {
    let apk = paths.update_apk();
    for path in [apk.with_extension("partial"), apk] {
        match std::fs::remove_file(&path) {
            Ok(()) => tracing::info!(path = %path.display(), "removed downloaded update"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => tracing::warn!(path = %path.display(), error = %e, "could not remove downloaded update"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steps::Sink;

    fn answer(tag: &str, asset: &str, digest: &str) -> String {
        format!(
            r#"{{"tag_name":"{tag}","html_url":"https://github.com/r/{tag}","assets":[
                {{"name":"SHA256SUMS","browser_download_url":"https://x/s","size":1,"digest":null}},
                {{"name":"{asset}","browser_download_url":"https://x/a","size":5,"digest":{digest}}}]}}"#
        )
    }

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse_version("0.10.0") > parse_version("0.9.9"));
        for bad in ["", "1.2", "1.2.3.4", "v1.2.3", "1.2.3-beta"] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
        assert!(parse_version(CURRENT_VERSION).is_some());
    }

    #[test]
    fn only_a_newer_release_is_offered() {
        let json = answer("0.10.0", "hd-mobile-0.10.0.apk", r#""sha256:ABCD""#);
        let release = newer_release(&json, "0.9.0").unwrap().unwrap();
        assert_eq!(release.version, "0.10.0");
        assert_eq!(release.url, "https://github.com/r/0.10.0");
        assert_eq!(
            release.apk,
            Some(Apk {
                url: "https://x/a".into(),
                size: 5,
                sha256: "abcd".into()
            })
        );
        assert_eq!(newer_release(&json, "0.10.0").unwrap(), None);
        assert_eq!(newer_release(&json, "1.0.0").unwrap(), None);
        assert!(newer_release("{}", "1.0.0").is_err());
    }

    #[test]
    fn an_unverifiable_apk_is_not_offered_for_install() {
        for json in [
            answer("2.0.0", "hd-mobile-2.0.0.apk", "null"),
            answer("2.0.0", "hd-mobile-2.0.0-unsigned.apk", r#""sha256:ab""#),
        ] {
            assert_eq!(newer_release(&json, "1.0.0").unwrap().unwrap().apk, None);
        }
    }

    const DATA: &[u8] = b"an update";

    fn apk() -> Apk {
        Apk {
            url: String::new(),
            size: DATA.len() as u64,
            sha256: crate::server::hex(&Sha256::digest(DATA)),
        }
    }

    fn forward() -> Forward {
        let sink: Sink = Arc::new(|_| {});
        Forward::new("update", sink)
    }

    #[test]
    fn a_download_is_saved_and_reused() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let dest = paths.update_apk();
        let cancel = AtomicBool::new(false);
        assert!(save(&read_ahead(DATA), &apk(), &dest, &cancel, STALL, &mut forward()).unwrap());
        assert_eq!(std::fs::read(&dest).unwrap(), DATA);
        // The URL is empty, so this would fail if it downloaded again.
        assert!(download(&paths, &apk(), &cancel, &mut forward()).unwrap());
        clean(&paths);
        assert!(!dest.exists());
    }

    #[test]
    fn damaged_downloads_leave_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("update.apk");
        let cancel = AtomicBool::new(false);
        for data in [&b"an updatE"[..], b"an up", b"an update and more", b""] {
            assert!(save(&read_ahead(data), &apk(), &dest, &cancel, STALL, &mut forward()).is_err());
        }
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn a_silent_connection_can_be_cancelled_and_times_out() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("update.apk");
        // The sender stays alive and sends nothing.
        let (_sender, silent) = sync_channel(1);
        let cancelled = AtomicBool::new(true);
        assert!(!save(&silent, &apk(), &dest, &cancelled, STALL, &mut forward()).unwrap());
        let running = AtomicBool::new(false);
        let error = save(&silent, &apk(), &dest, &running, Duration::from_millis(5), &mut forward()).unwrap_err();
        assert!(error.to_string().contains("stalled"));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}
