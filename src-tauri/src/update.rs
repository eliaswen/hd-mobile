//! Updates of hd-mobile itself: asks GitHub for the latest release, and
//! downloads its APK for the system installer. Android only installs it over
//! this app when both are signed with the same key.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::message::{Failure, Message};
use crate::paths::Paths;
use crate::steps::Forward;

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const LATEST_URL: &str = "https://api.github.com/repos/eliaswen/hd-mobile/releases/latest";

/// Give up on a download that delivers nothing for this long.
const STALL: Duration = Duration::from_secs(30);

pub struct UpdateGuard<'a>(&'a AtomicBool);
impl Drop for UpdateGuard<'_> {
    fn drop(&mut self) { self.0.store(false, Ordering::Release); }
}
pub fn claim_update(slot: &AtomicBool) -> Option<UpdateGuard<'_>> {
    slot.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).ok().map(|_| UpdateGuard(slot))
}

pub fn ready(paths: &Paths, apk: &Apk) -> bool {
    file_sha256(&paths.update_apk()).is_ok_and(|hash| hash == apk.sha256)
}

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
#[serde(rename_all = "camelCase")]
pub struct Apk {
    #[serde(skip)]
    pub url: String,
    pub size: u64,
    pub download_size: u64,
    #[serde(skip)]
    delta: Option<Delta>,
    /// Lowercase hex.
    #[serde(skip)]
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Delta {
    url: String,
    size: u64,
    sha256: String,
    source: PathBuf,
    source_sha256: String,
}

/// The ABI of the native library currently executing, including universal builds.
fn running_abi() -> Option<&'static str> {
    match std::env::consts::ARCH {
        "aarch64" => Some("arm64-v8a"),
        "arm" => Some("armeabi-v7a"),
        "x86_64" => Some("x86_64"),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UpdateOutcome {
    /// "Install unknown apps" is off for this app.
    NeedsPermission,
    /// Rarely seen: Android closes the app to replace it.
    Installed,
    Cancelled,
    Failed { error: Failure },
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
fn newer_release(json: &str, current: &str, abi: Option<&str>, source: Option<&Path>) -> Result<Option<Release>> {
    let release: GithubRelease = serde_json::from_str(json).context("GitHub's answer was not understood")?;
    let latest = parse_version(&release.tag_name)
        .with_context(|| format!("the latest release has an unknown version: {}", release.tag_name))?;
    let current = parse_version(current).with_context(|| format!("this build has an unknown version: {current}"))?;
    if latest <= current {
        return Ok(None);
    }
    let universal = format!("hd-mobile-{}.apk", release.tag_name);
    let specific = abi.map(|abi| format!("hd-mobile-{}-{abi}.apk", release.tag_name));
    let verified = |a: &&GithubAsset| asset_hash(a).is_some();
    let asset = specific.as_ref()
        .and_then(|name| release.assets.iter().filter(verified).find(|a| &a.name == name))
        .or_else(|| release.assets.iter().filter(verified).find(|a| a.name == universal));
    let apk = asset.map(|asset| {
        let mut apk = Apk {
            url: asset.browser_download_url.clone(),
            size: asset.size,
            download_size: asset.size,
            sha256: asset_hash(asset).unwrap(),
            delta: None,
        };
        // Patches always reconstruct a specific ABI's signed APK. Hash the
        // installed file only when this release actually has patch candidates.
        if specific.as_ref() == Some(&asset.name) {
            let prefix = format!("{}-from-", asset.name.trim_end_matches(".apk"));
            if release.assets.iter().any(|a| a.name.starts_with(&prefix))
                && let Some((source, hash)) = source.and_then(|p| file_sha256(p).ok().map(|hash| (p, hash)))
            {
                let name = format!("{prefix}{hash}.delta");
                if let Some((delta, sha256)) = release.assets.iter()
                    .find(|a| a.name == name && a.size < asset.size)
                    .and_then(|a| asset_hash(a).map(|hash| (a, hash)))
                {
                    apk.download_size = delta.size;
                    apk.delta = Some(Delta {
                        url: delta.browser_download_url.clone(),
                        size: delta.size,
                        sha256,
                        source: source.to_path_buf(),
                        source_sha256: hash,
                    });
                }
            }
        }
        apk
    });
    Ok(Some(Release {
        version: release.tag_name,
        url: release.html_url,
        apk,
    }))
}

fn asset_hash(asset: &GithubAsset) -> Option<String> {
    let hash = asset.digest.as_ref()?.strip_prefix("sha256:")?;
    (hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())).then(|| hash.to_ascii_lowercase())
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

/// Fetch notes for the exact bundled server, rather than the latest server.
pub fn server_release_notes() -> Result<String> {
    let url = format!("https://api.github.com/repos/eliaswen/hd-server/releases/tags/{}", crate::steps::SERVER_VERSION);
    let mut response = agent().get(&url)
        .header("Accept", "application/vnd.github+json")
        .config().timeout_global(Some(Duration::from_secs(30))).build()
        .call().context(Message::GithubUnreachable)?;
    let json = response.body_mut().read_to_string().context("Could not read GitHub's answer")?;
    #[derive(Deserialize)]
    struct Notes { body: Option<String> }
    let notes: Notes = serde_json::from_str(&json).context("Could not read server release notes")?;
    Ok(notes.body.unwrap_or_default())
}

/// Ask GitHub for the latest release. `None` when this build is up to date.
pub fn check(source: Option<&Path>) -> Result<Option<Release>> {
    let mut response = agent()
        .get(LATEST_URL)
        .header("Accept", "application/vnd.github+json")
        .config()
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .call()
        .context(Message::GithubUnreachable)?;
    let json = response.body_mut().read_to_string().context("Could not read GitHub's answer")?;
    newer_release(&json, CURRENT_VERSION, running_abi(), source)
}

/// Download `apk` to [`Paths::update_apk`] and verify it. A verified file from
/// an earlier try is used again. False when `cancel` was set.
pub fn download(paths: &Paths, apk: &Apk, cancel: &AtomicBool, progress: &mut Forward) -> Result<bool> {
    download_with(paths, apk, cancel, progress, &mut fetch)
}

fn download_with(
    paths: &Paths,
    apk: &Apk,
    cancel: &AtomicBool,
    progress: &mut Forward,
    fetch: &mut impl FnMut(&Apk, &Path, &AtomicBool, &mut Forward) -> Result<bool>,
) -> Result<bool> {
    let dest = paths.update_apk();
    if ready(paths, apk) {
        return Ok(true);
    }
    if let Some(delta) = &apk.delta {
        let result = download_delta(paths, apk, delta, cancel, progress, fetch);
        match result {
            Ok(done) => return Ok(done),
            Err(_) if cancel.load(Ordering::SeqCst) => return Ok(false),
            Err(error) => tracing::warn!(%error, "delta update failed; downloading the full APK"),
        }
    }
    fetch(apk, &dest, cancel, progress)
}

fn fetch(apk: &Apk, dest: &Path, cancel: &AtomicBool, progress: &mut Forward) -> Result<bool> {
    if cancel.load(Ordering::SeqCst) {
        return Ok(false);
    }
    progress.report(Message::DownloadingUpdate);
    let response = agent().get(&apk.url).call().context(Message::DownloadFailed)?;
    let done = save(&read_ahead(response.into_body().into_reader()), apk, dest, cancel, STALL, progress)?;
    if done {
        progress.report(Message::UpdateVerified);
    }
    Ok(done)
}

fn download_delta(
    paths: &Paths,
    apk: &Apk,
    delta: &Delta,
    cancel: &AtomicBool,
    progress: &mut Forward,
    fetch: &mut impl FnMut(&Apk, &Path, &AtomicBool, &mut Forward) -> Result<bool>,
) -> Result<bool> {
    let patch = paths.cache.join("update.delta");
    let result = (|| {
        let source = std::fs::File::open(&delta.source)?;
        // SAFETY: Android owns this installed APK; hd-mobile never writes it.
        // Package replacement installs a new file, leaving this open inode intact.
        let source = unsafe { memmap2::Mmap::map(&source)? };
        if crate::server::hex(&Sha256::digest(&source)) != delta.source_sha256 {
            bail!("the installed APK no longer matches the delta");
        }
        let payload = Apk {
            url: delta.url.clone(), size: delta.size, download_size: delta.size,
            sha256: delta.sha256.clone(), delta: None,
        };
        if !fetch(&payload, &patch, cancel, progress)? {
            return Ok(false);
        }
        apply_delta(&source, &std::fs::read(&patch)?, apk, &paths.update_apk(), cancel)
    })();
    let _ = std::fs::remove_file(patch);
    result
}

/// Bound output size and honour cancellation while the patcher streams to disk.
struct PatchOutput<'a> {
    file: std::fs::File,
    remaining: u64,
    cancel: &'a AtomicBool,
}

impl Write for PatchOutput<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        if self.cancel.load(Ordering::SeqCst) {
            return Err(std::io::Error::other("update cancelled"));
        }
        if data.len() as u64 > self.remaining {
            return Err(std::io::Error::other("delta output exceeds APK size"));
        }
        let written = self.file.write(data)?;
        self.remaining -= written as u64;
        Ok(written)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

fn apply_delta(source: &[u8], patch: &[u8], apk: &Apk, dest: &Path, cancel: &AtomicBool) -> Result<bool> {
    let partial = dest.with_extension("partial");
    let result = (|| {
        if cancel.load(Ordering::SeqCst) {
            return Ok(false);
        }
        let patcher = qbsdiff::Bspatch::new(patch)?;
        if patcher.hint_target_size() != apk.size {
            bail!("delta target size does not match the APK");
        }
        let mut output = PatchOutput {
            file: std::fs::File::create(&partial)?, remaining: apk.size, cancel,
        };
        patcher.apply(source, &mut output)?;
        output.file.sync_all()?;
        drop(output);
        if file_sha256(&partial)? != apk.sha256 {
            bail!(Message::DownloadDamaged);
        }
        if cancel.load(Ordering::SeqCst) {
            return Ok(false);
        }
        std::fs::rename(&partial, dest)?;
        Ok(true)
    })();
    if !matches!(result, Ok(true)) {
        let _ = std::fs::remove_file(partial);
    }
    result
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
                Ok(chunk) => chunk.context(Message::DownloadInterrupted)?,
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) if last.elapsed() >= stall => {
                    bail!(Message::DownloadStalled)
                }
                Err(RecvTimeoutError::Timeout) => continue,
            };
            last = Instant::now();
            received += chunk.len() as u64;
            if received > apk.size {
                bail!(Message::DownloadTooLarge);
            }
            hash.update(&chunk);
            out.write_all(&chunk).context("writing the update")?;
            progress.entry(received as usize, apk.size as usize, "");
        }
        if received != apk.size || crate::server::hex(&hash.finalize()) != apk.sha256 {
            bail!(Message::DownloadDamaged);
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

/// Remove incomplete files at startup, retaining the APK for later verification.
pub fn clean_startup(paths: &Paths) {
    let apk = paths.update_apk();
    let delta = paths.cache.join("update.delta");
    for path in [apk.with_extension("partial"), delta] {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::steps::Sink;
    use crate::settings::UpdateSettings;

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
        let json = answer("0.10.0", "hd-mobile-0.10.0.apk", r#""sha256:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA""#);
        let release = newer_release(&json, "0.9.0", None, None).unwrap().unwrap();
        assert_eq!(release.version, "0.10.0");
        assert_eq!(release.url, "https://github.com/r/0.10.0");
        assert_eq!(
            release.apk,
            Some(Apk {
                url: "https://x/a".into(),
                size: 5,
                sha256: "a".repeat(64),
                download_size: 5,
                delta: None
            })
        );
        assert_eq!(newer_release(&json, "0.10.0", None, None).unwrap(), None);
        assert_eq!(newer_release(&json, "1.0.0", None, None).unwrap(), None);
        assert!(newer_release("{}", "1.0.0", None, None).is_err());
    }

    #[test]
    fn an_unverifiable_apk_is_not_offered_for_install() {
        for json in [
            answer("2.0.0", "hd-mobile-2.0.0.apk", "null"),
            answer("2.0.0", "hd-mobile-2.0.0-unsigned.apk", r#""sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa""#),
        ] {
            assert_eq!(newer_release(&json, "1.0.0", None, None).unwrap().unwrap().apk, None);
        }
    }

    fn release_with_assets(assets: serde_json::Value) -> String {
        serde_json::json!({"tag_name": "2.0.0", "html_url": "https://example.com/release", "assets": assets}).to_string()
    }

    fn asset(name: &str, size: u64, hash: &str) -> serde_json::Value {
        serde_json::json!({"name": name, "browser_download_url": format!("https://example.com/{name}"),
            "size": size, "digest": format!("sha256:{hash}")})
    }

    #[test]
    fn selects_each_running_architecture_and_falls_back_to_universal() {
        let hash = "a".repeat(64);
        let mut assets = vec![asset("hd-mobile-2.0.0.apk", 100, &hash)];
        for abi in ["arm64-v8a", "armeabi-v7a", "x86_64"] {
            assets.push(asset(&format!("hd-mobile-2.0.0-{abi}.apk"), 50, &hash));
        }
        let json = release_with_assets(serde_json::json!(assets));
        for abi in ["arm64-v8a", "armeabi-v7a", "x86_64"] {
            let apk = newer_release(&json, "1.0.0", Some(abi), None).unwrap().unwrap().apk.unwrap();
            assert!(apk.url.ends_with(&format!("-{abi}.apk")));
            assert_eq!(apk.download_size, 50);
        }
        for abi in [None, Some("unsupported")] {
            let apk = newer_release(&json, "1.0.0", abi, None).unwrap().unwrap().apk.unwrap();
            assert!(apk.url.ends_with("hd-mobile-2.0.0.apk"));
        }
        let json = release_with_assets(serde_json::json!([
            asset("hd-mobile-2.0.0.apk", 100, &hash),
            asset("hd-mobile-2.0.0-arm64-v8a.apk", 50, "invalid"),
        ]));
        assert_eq!(newer_release(&json, "1.0.0", Some("arm64-v8a"), None).unwrap().unwrap().apk.unwrap().size, 100);
    }

    #[test]
    fn delta_requires_the_exact_installed_apk_and_a_smaller_verified_patch() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("installed.apk");
        std::fs::write(&source, b"universal installed APK").unwrap();
        let hash = file_sha256(&source).unwrap();
        let name = format!("hd-mobile-2.0.0-arm64-v8a-from-{hash}.delta");
        let target = asset("hd-mobile-2.0.0-arm64-v8a.apk", 1000, &"a".repeat(64));
        for (size, digest, selected) in [(100, "b".repeat(64), true), (1000, "b".repeat(64), false), (100, "bad".into(), false)] {
            let json = release_with_assets(serde_json::json!([target, asset(&name, size, &digest)]));
            let apk = newer_release(&json, "1.0.0", Some("arm64-v8a"), Some(&source)).unwrap().unwrap().apk.unwrap();
            assert_eq!(apk.delta.is_some(), selected);
            assert_eq!(apk.download_size, if selected { 100 } else { 1000 });
        }
        let json = release_with_assets(serde_json::json!([target, asset(&name, 100, &"b".repeat(64))]));
        std::fs::write(&source, b"same version but different APK").unwrap();
        assert!(newer_release(&json, "1.0.0", Some("arm64-v8a"), Some(&source)).unwrap().unwrap().apk.unwrap().delta.is_none());
        assert!(newer_release(&json, "1.0.0", Some("arm64-v8a"), None).unwrap().unwrap().apk.unwrap().delta.is_none());
    }

    #[test]
    fn reconstructs_exact_bytes_and_rejects_damaged_or_cancelled_patches() {
        let source = b"an earlier APK with native libraries and a signature";
        let target = b"a newer APK with updated libraries and a new signature";
        let mut patch = Vec::new();
        qbsdiff::Bsdiff::new(source, target).compare(&mut patch).unwrap();
        let mut apk = apk();
        apk.size = target.len() as u64;
        apk.sha256 = crate::server::hex(&Sha256::digest(target));
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("update.apk");
        let cancel = AtomicBool::new(false);
        assert!(apply_delta(source, &patch, &apk, &dest, &cancel).unwrap());
        assert_eq!(std::fs::read(&dest).unwrap(), target);
        std::fs::remove_file(&dest).unwrap();
        assert!(apply_delta(b"wrong APK", &patch, &apk, &dest, &cancel).is_err());
        assert!(apply_delta(source, b"broken delta", &apk, &dest, &cancel).is_err());
        apk.size += 1;
        assert!(apply_delta(source, &patch, &apk, &dest, &cancel).is_err());
        apk.size -= 1;
        apk.sha256 = "f".repeat(64);
        assert!(apply_delta(source, &patch, &apk, &dest, &cancel).is_err());
        cancel.store(true, Ordering::SeqCst);
        assert!(!apply_delta(source, &patch, &apk, &dest, &cancel).unwrap());
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    #[test]
    fn cancellation_during_reconstruction_stops_writes_and_output_is_bounded() {
        let dir = tempfile::tempdir().unwrap();
        let cancel = AtomicBool::new(false);
        let mut output = PatchOutput {
            file: std::fs::File::create(dir.path().join("partial")).unwrap(),
            remaining: 3,
            cancel: &cancel,
        };
        assert!(output.write_all(b"too large").is_err());
        output.write_all(b"ok").unwrap();
        cancel.store(true, Ordering::SeqCst);
        assert!(output.write_all(b"!").is_err());
        assert_eq!(std::fs::read(dir.path().join("partial")).unwrap(), b"ok");
    }

    #[test]
    fn downloads_only_the_patch_or_falls_back_to_full_without_ignoring_cancel() {
        let source = b"an earlier APK";
        let mut patch = Vec::new();
        qbsdiff::Bsdiff::new(source, DATA).compare(&mut patch).unwrap();
        for case in ["good", "corrupt", "wrong-base", "cancel"] {
            let dir = tempfile::tempdir().unwrap();
            let paths = Paths::new(dir.path(), dir.path());
            let installed = dir.path().join("installed.apk");
            std::fs::write(&installed, if case == "wrong-base" { &b"changed"[..] } else { source }).unwrap();
            let cancel = AtomicBool::new(false);
            let mut apk = apk();
            apk.url = "full".into();
            apk.delta = Some(Delta {
                url: "patch".into(), size: patch.len() as u64,
                sha256: crate::server::hex(&Sha256::digest(&patch)),
                source: installed,
                source_sha256: crate::server::hex(&Sha256::digest(source)),
            });
            let mut calls = Vec::new();
            let result = download_with(&paths, &apk, &cancel, &mut forward(), &mut |asset, dest, cancel, progress| {
                calls.push(asset.url.clone());
                let bytes: &[u8] = if asset.url == "full" { DATA } else if case == "corrupt" { b"broken" } else { &patch };
                let done = save(&read_ahead(std::io::Cursor::new(bytes.to_vec())), asset, dest, cancel, STALL, progress)?;
                if case == "cancel" {
                    cancel.store(true, Ordering::SeqCst);
                }
                Ok(done)
            }).unwrap();
            assert_eq!(result, case != "cancel");
            let expected = match case {
                "corrupt" => vec!["patch", "full"],
                "wrong-base" => vec!["full"],
                _ => vec!["patch"],
            };
            assert_eq!(calls, expected);
            if result {
                assert_eq!(std::fs::read(paths.update_apk()).unwrap(), DATA);
            } else {
                assert!(!paths.update_apk().exists());
            }
            assert!(!paths.cache.join("update.delta").exists());
            assert!(!paths.cache.join("update.partial").exists());
        }
    }

    #[test]
    fn update_download_is_opt_in_for_existing_and_new_settings() {
        let old: UpdateSettings = serde_json::from_str(r#"{"check":true}"#).unwrap();
        assert!(!old.auto_download);
        assert!(!UpdateSettings::default().auto_download);
        let enabled: UpdateSettings = serde_json::from_str(r#"{"autoDownload":true}"#).unwrap();
        assert!(enabled.auto_download);
    }

    #[test]
    fn update_operation_excludes_download_install_and_cleanup_until_dropped() {
        let slot = AtomicBool::new(false);
        let guard = claim_update(&slot).unwrap();
        assert!(claim_update(&slot).is_none());
        drop(guard);
        assert!(claim_update(&slot).is_some());
    }

    #[test]
    fn startup_cleanup_preserves_verified_download_for_reuse() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path(), dir.path());
        std::fs::write(paths.update_apk(), DATA).unwrap();
        std::fs::write(paths.update_apk().with_extension("partial"), b"partial").unwrap();
        clean_startup(&paths);
        assert_eq!(std::fs::read(paths.update_apk()).unwrap(), DATA);
        assert!(!paths.update_apk().with_extension("partial").exists());
        assert!(download(&paths, &apk(), &AtomicBool::new(false), &mut forward()).unwrap());
    }

    #[test]
    fn removes_abandoned_patch_and_apk_files() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path(), dir.path());
        for name in ["update.apk", "update.delta", "update.partial"] {
            std::fs::write(dir.path().join(name), b"abandoned").unwrap();
        }
        crate::storage::cleanup(&paths).unwrap();
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    }

    const DATA: &[u8] = b"an update";

    fn apk() -> Apk {
        Apk {
            url: String::new(),
            size: DATA.len() as u64,
            download_size: DATA.len() as u64,
            delta: None,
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
        crate::storage::cleanup(&paths).unwrap();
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
