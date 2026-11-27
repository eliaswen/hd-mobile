//! The patcher's signing keystore. It must stay the same for the life of an
//! install, so that re-patched games install as updates and keep their data.

use anyhow::{Context, Result, bail};
use hd_patcher::signing::SigningKey;

use crate::paths::Paths;

/// Alias of the key inside `signing.p12`.
pub const KEY_ALIAS: &str = "hd-mobile";

/// The keystore password, created (random) together with the keystore.
fn password(paths: &Paths, create: bool) -> Result<Option<String>> {
    let path = paths.signing_password();
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let text = text.trim().to_string();
            if text.is_empty() {
                bail!("the keystore password file {} is empty", path.display());
            }
            Ok(Some(text))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if !create {
                return Ok(None);
            }
            if paths.signing_keystore().exists() {
                bail!(
                    "the signing keystore exists but its password is missing; restore a backup that holds both"
                );
            }
            let mut bytes = [0u8; 24];
            getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no random source: {e}"))?;
            let text = crate::server::hex(&bytes);
            crate::settings::write_atomic(&path, text.as_bytes())?;
            Ok(Some(text))
        }
        Err(e) => Err(e).with_context(|| format!("reading {}", path.display())),
    }
}

/// Load the signing key, creating keystore and password on first use.
pub fn load_or_create(paths: &Paths) -> Result<SigningKey> {
    let password = password(paths, true)?.context("no keystore password")?;
    let (key, created) =
        SigningKey::load_or_create(&paths.signing_keystore(), &password, KEY_ALIAS)
            .context("loading the signing keystore")?;
    if created {
        tracing::info!(
            certificate = %key.certificate_sha256(),
            "created the signing keystore; back it up from Settings"
        );
    }
    Ok(key)
}

/// The certificate SHA-256 of an existing keystore, without creating one.
pub fn certificate(paths: &Paths) -> Result<Option<String>> {
    if !paths.signing_keystore().exists() {
        return Ok(None);
    }
    let password = password(paths, false)?.context("the keystore password is missing")?;
    let data = std::fs::read(paths.signing_keystore()).context("reading the signing keystore")?;
    let key = SigningKey::from_pkcs12(&data, &password, KEY_ALIAS)
        .context("opening the signing keystore")?;
    Ok(Some(key.certificate_sha256()))
}
