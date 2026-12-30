//! Backup archives: the signing keystore and its password, the server key,
//! the accounts and the settings, in one zip. With a passphrase, the zip is
//! encrypted with age (scrypt); without one it is written as is.
//!
//! Import checks everything before it touches a file, then swaps the new
//! files in. Resources and APKs are not included: they come from the APK.

use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek, Write};
use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use crate::message::Message;
use crate::paths::Paths;
use crate::settings::{Settings, write_atomic};

pub const FORMAT: u32 = 1;
const MAX_BYTES: u64 = 512 << 20;

fn copy_limited(input: impl Read, mut output: impl Write, limit: u64) -> Result<u64> {
    let size = std::io::copy(&mut input.take(limit + 1), &mut output)?;
    if size > limit {
        bail!(Message::BackupTooLarge);
    }
    Ok(size)
}

/// Providers may return a pipe with no useful length. Stream to a temporary
/// file so an oversized pick cannot exhaust memory or replace a good import.
pub fn stage_import(file: std::fs::File, paths: &Paths) -> Result<bool> {
    if file.metadata().is_ok_and(|info| info.len() > MAX_BYTES) {
        bail!(Message::BackupTooLarge);
    }
    std::fs::create_dir_all(&paths.cache)?;
    let mut tmp = tempfile::NamedTempFile::new_in(&paths.cache)?;
    let size = copy_limited(file, &mut tmp, MAX_BYTES).context("reading the backup")?;
    let mut header = [0; AGE_MAGIC.len()];
    if size >= header.len() as u64 {
        tmp.rewind()?;
        tmp.read_exact(&mut header)?;
    }
    tmp.persist(paths.pending_import())?;
    Ok(is_encrypted(&header))
}

const AGE_MAGIC: &[u8] = b"age-encryption.org/v1";

const SETTINGS: &str = "settings.json";
const KEYSTORE: &str = "signing/signing.p12";
const PASSWORD: &str = "signing/signing.password";
const SERVER_KEY: &str = "server/server-key.bin";
const ACCOUNTS: &str = "server/accounts/";

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    format: u32,
    app_version: String,
    created: u64,
}

/// What an archive held, for the UI.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Contents {
    pub keystore: bool,
    pub server_key: bool,
    pub accounts: usize,
}

/// Build the archive. `passphrase` encrypts it.
pub fn export(paths: &Paths, settings: &Settings, passphrase: Option<&str>) -> Result<(Vec<u8>, Contents)> {
    let mut entries: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let manifest = Manifest {
        format: FORMAT,
        app_version: env!("CARGO_PKG_VERSION").into(),
        created: crate::logging::now_millis(),
    };
    entries.insert("manifest.json".into(), serde_json::to_vec_pretty(&manifest)?);
    entries.insert(SETTINGS.into(), settings.to_json()?.into_bytes());
    for (name, path) in [
        (KEYSTORE, paths.signing_keystore()),
        (PASSWORD, paths.signing_password()),
        (SERVER_KEY, paths.server_key()),
    ] {
        match std::fs::read(&path) {
            Ok(data) => {
                entries.insert(name.into(), data);
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        }
    }
    let accounts = paths.accounts_dir();
    let mut account_files = 0;
    if accounts.is_dir() {
        for file in walk(&accounts)? {
            let relative = file.strip_prefix(&accounts)?;
            let name = format!("{ACCOUNTS}{}", to_zip_name(relative)?);
            entries.insert(name, std::fs::read(&file).with_context(|| format!("reading {}", file.display()))?);
            account_files += 1;
        }
    }
    let contents = Contents {
        keystore: entries.contains_key(KEYSTORE),
        server_key: entries.contains_key(SERVER_KEY),
        accounts: account_files,
    };

    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .unix_permissions(0o600);
    for (name, data) in &entries {
        zip.start_file(name.as_str(), options)?;
        zip.write_all(data)?;
    }
    let bytes = zip.finish()?.into_inner();
    let bytes = match passphrase {
        Some(passphrase) => encrypt(&bytes, passphrase)?,
        None => bytes,
    };
    Ok((bytes, contents))
}

pub fn is_encrypted(data: &[u8]) -> bool {
    data.starts_with(AGE_MAGIC)
}

fn encrypt(data: &[u8], passphrase: &str) -> Result<Vec<u8>> {
    if passphrase.is_empty() {
        bail!("the passphrase must not be empty");
    }
    let encryptor =
        age::Encryptor::with_user_passphrase(age::secrecy::SecretString::from(passphrase.to_string()));
    let mut out = Vec::new();
    let mut writer = encryptor.wrap_output(&mut out).context("encrypting the backup")?;
    writer.write_all(data)?;
    writer.finish().context("encrypting the backup")?;
    Ok(out)
}

fn decrypt(data: &[u8], passphrase: &str) -> Result<Vec<u8>> {
    let decryptor = age::Decryptor::new(data).context("the backup's encryption header is damaged")?;
    let identity = age::scrypt::Identity::new(age::secrecy::SecretString::from(passphrase.to_string()));
    let mut reader = decryptor
        .decrypt(std::iter::once(&identity as &dyn age::Identity))
        .map_err(|e| match e {
            age::DecryptError::DecryptionFailed | age::DecryptError::NoMatchingKeys => {
                Message::WrongPassphrase.into()
            }
            other => anyhow::anyhow!("decrypting the backup: {other}"),
        })?;
    let mut out = Vec::new();
    reader.read_to_end(&mut out).context("decrypting the backup")?;
    Ok(out)
}

/// The folder (with its slash) around the backup's files, or "". Unpacking a
/// backup and zipping it again, as file managers do, adds one.
fn wrapper_folder(names: &[String]) -> &str {
    if names.iter().any(|name| name == "manifest.json") {
        return "";
    }
    names
        .iter()
        .filter_map(|name| name.strip_suffix("manifest.json"))
        .find(|folder| folder.ends_with('/') && folder.matches('/').count() == 1)
        .unwrap_or("")
}

/// A checked archive, ready to apply.
pub struct Restore {
    pub settings: Settings,
    pub contents: Contents,
    entries: BTreeMap<String, Vec<u8>>,
}

/// Decrypt (when needed), unpack and check an archive without writing anything.
pub fn read(data: &[u8], passphrase: Option<&str>) -> Result<Restore> {
    let plain;
    let data = if is_encrypted(data) {
        let passphrase = passphrase.context(Message::BackupEncrypted)?;
        plain = decrypt(data, passphrase)?;
        &plain[..]
    } else {
        data
    };
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).context(Message::NotABackup)?;
    let mut names = Vec::new();
    for index in 0..zip.len() {
        names.push(zip.by_index_raw(index)?.name()?.into_owned());
    }
    let wrapper = wrapper_folder(&names);
    let mut entries = BTreeMap::new();
    let mut remaining = MAX_BYTES;
    for index in 0..zip.len() {
        let mut file = zip.by_index(index)?;
        if file.is_dir() {
            continue;
        }
        let full_name = file.name()?.into_owned();
        // Only names this app writes, and none that escape the target.
        // `enclosed_name` allows a ".." that stays inside the zip, which could
        // still leave the accounts folder.
        if file.enclosed_name().is_none() || full_name.contains('\\') || full_name.split('/').any(|p| p == "..") {
            bail!("the backup has an unsafe entry name: {full_name}");
        }
        let name = full_name.strip_prefix(wrapper).unwrap_or(&full_name).to_string();
        let known = matches!(name.as_str(), "manifest.json" | SETTINGS | KEYSTORE | PASSWORD | SERVER_KEY)
            || name.starts_with(ACCOUNTS);
        if !known {
            bail!("the backup has an unexpected entry: {name}");
        }
        let mut bytes = Vec::new();
        remaining -= copy_limited(&mut file, &mut bytes, remaining)?;
        entries.insert(name, bytes);
    }
    let manifest: Manifest = serde_json::from_slice(
        entries.get("manifest.json").context(Message::NotABackup)?,
    )
    .context("the backup manifest is damaged")?;
    if manifest.format != FORMAT {
        bail!(Message::BackupFormat { format: manifest.format, supported: FORMAT });
    }
    let settings_text = std::str::from_utf8(entries.get(SETTINGS).context("the backup has no settings")?)
        .context("the backup's settings are not text")?;
    let (settings, _) = Settings::from_json(settings_text).context("the backup's settings are invalid")?;

    match (entries.get(KEYSTORE), entries.get(PASSWORD)) {
        (Some(keystore), Some(password)) => {
            let password = std::str::from_utf8(password).context("the keystore password is not text")?;
            hd_patcher::signing::SigningKey::from_pkcs12(keystore, password.trim(), crate::signing::KEY_ALIAS)
                .context("the backup's signing keystore does not open with its password")?;
        }
        (None, None) => {}
        _ => bail!("the backup has a keystore without its password, or the other way round"),
    }
    if let Some(key) = entries.get(SERVER_KEY)
        && key.len() != 32
    {
        bail!("the backup's server key is damaged");
    }
    let contents = Contents {
        keystore: entries.contains_key(KEYSTORE),
        server_key: entries.contains_key(SERVER_KEY),
        accounts: entries.keys().filter(|k| k.starts_with(ACCOUNTS)).count(),
    };
    Ok(Restore {
        settings,
        contents,
        entries,
    })
}

/// A crash between renames leaves only the previous accounts and staging.
/// Once the live directory is present again, it wins over either leftover.
pub fn recover_accounts(paths: &Paths) -> Result<()> {
    let live = paths.accounts_dir();
    let old = live.with_file_name("accounts.old");
    if old.try_exists()? {
        if live.is_dir() {
            remove_dir_if_exists(&old)?;
        } else {
            std::fs::rename(&old, &live).context("recovering the previous accounts")?;
        }
    }
    remove_dir_if_exists(&live.with_file_name("accounts.restore"))
}

impl Restore {
    /// Replace the current files with the archive's. Files the archive does
    /// not have (e.g. no keystore yet) are left alone, except the accounts,
    /// which are replaced as a whole.
    pub fn apply(self, paths: &Paths) -> Result<Settings> {
        // Stage the accounts first, so a failure leaves the current ones.
        let accounts = paths.accounts_dir();
        let staged = accounts.with_file_name("accounts.restore");
        recover_accounts(paths)?;
        std::fs::create_dir_all(&staged).with_context(|| format!("creating {}", staged.display()))?;
        for (name, data) in &self.entries {
            if let Some(relative) = name.strip_prefix(ACCOUNTS) {
                let target = staged.join(relative);
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&target, data).with_context(|| format!("writing {}", target.display()))?;
            }
        }
        for (name, path) in [
            (KEYSTORE, paths.signing_keystore()),
            (PASSWORD, paths.signing_password()),
            (SERVER_KEY, paths.server_key()),
        ] {
            if let Some(data) = self.entries.get(name) {
                write_atomic(&path, data)?;
            }
        }
        let old = accounts.with_file_name("accounts.old");
        if accounts.try_exists()? {
            std::fs::rename(&accounts, &old).context("moving the current accounts aside")?;
        }
        if let Err(error) = std::fs::rename(&staged, &accounts) {
            recover_accounts(paths)?;
            return Err(error).context("moving the restored accounts in");
        }
        remove_dir_if_exists(&old)?;
        self.settings.save(&paths.settings())?;
        Ok(self.settings)
    }
}

fn remove_dir_if_exists(path: &Path) -> Result<()> {
    match std::fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e).with_context(|| format!("removing {}", path.display())),
    }
}

/// Every file under `dir`, sorted.
fn walk(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    Ok(files)
}

fn to_zip_name(relative: &Path) -> Result<String> {
    let mut parts = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(part) => parts.push(part.to_str().context("a file name is not valid UTF-8")?),
            _ => bail!("unexpected path {}", relative.display()),
        }
    }
    Ok(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        (dir, paths)
    }

    fn populate(paths: &Paths) -> Settings {
        crate::signing::load_or_create(paths).unwrap();
        hd_server::public_key(&paths.server_key()).unwrap();
        let accounts = paths.accounts_dir();
        std::fs::create_dir_all(accounts.join("42")).unwrap();
        std::fs::write(accounts.join("accounts.json"), b"{\"next\":43}").unwrap();
        std::fs::write(accounts.join("42/home.json"), b"{\"farm\":true}").unwrap();
        let mut settings = Settings::default();
        settings.server.cash = Some(1234);
        settings.save(&paths.settings()).unwrap();
        settings
    }

    fn snapshot(paths: &Paths) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files: Vec<_> = [paths.signing_keystore(), paths.signing_password(), paths.server_key()]
            .into_iter()
            .map(|p| (p.clone(), std::fs::read(&p).unwrap()))
            .collect();
        for file in walk(&paths.accounts_dir()).unwrap() {
            files.push((file.clone(), std::fs::read(&file).unwrap()));
        }
        files
    }

    fn wipe(paths: &Paths) {
        std::fs::remove_dir_all(&paths.files).unwrap();
    }

    #[test]
    fn interrupted_swap_recovers_only_when_live_accounts_are_missing() {
        let (_dir, paths) = setup();
        let live = paths.accounts_dir();
        let old = live.with_file_name("accounts.old");
        let staged = live.with_file_name("accounts.restore");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("farm"), b"original").unwrap();
        std::fs::create_dir_all(&staged).unwrap();
        recover_accounts(&paths).unwrap();
        assert_eq!(std::fs::read(live.join("farm")).unwrap(), b"original");
        assert!(!staged.exists());

        std::fs::rename(&live, &old).unwrap();
        std::fs::create_dir(&live).unwrap();
        std::fs::write(live.join("farm"), b"restored").unwrap();
        recover_accounts(&paths).unwrap();
        assert_eq!(std::fs::read(live.join("farm")).unwrap(), b"restored");
        assert!(!old.exists());
    }

    #[test]
    fn unknown_length_input_stops_at_limit_plus_one() {
        let mut input = Cursor::new([0; 100]);
        let error = copy_limited(&mut input, std::io::sink(), 10).unwrap_err();
        assert_eq!(error.downcast_ref::<Message>(), Some(&Message::BackupTooLarge));
        assert_eq!(input.position(), 11);
        assert_eq!(copy_limited(&[0; 10][..], std::io::sink(), 10).unwrap(), 10);
    }

    #[test]
    fn oversized_pick_preserves_the_pending_import() {
        let (dir, paths) = setup();
        let source = dir.path().join("picked");
        std::fs::write(&source, AGE_MAGIC).unwrap();
        assert!(stage_import(std::fs::File::open(&source).unwrap(), &paths).unwrap());
        std::fs::File::create(&source).unwrap().set_len(MAX_BYTES + 1).unwrap();
        let error = stage_import(std::fs::File::open(source).unwrap(), &paths).unwrap_err();
        assert_eq!(error.downcast_ref::<Message>(), Some(&Message::BackupTooLarge));
        assert_eq!(std::fs::read(paths.pending_import()).unwrap(), AGE_MAGIC);
    }

    #[test]
    fn plain_round_trip() {
        let (_dir, paths) = setup();
        let settings = populate(&paths);
        let before = snapshot(&paths);
        let certificate = crate::signing::certificate(&paths).unwrap();

        let (data, contents) = export(&paths, &settings, None).unwrap();
        assert!(!is_encrypted(&data));
        assert_eq!(
            contents,
            Contents {
                keystore: true,
                server_key: true,
                accounts: 2
            }
        );

        wipe(&paths);
        let restore = read(&data, None).unwrap();
        assert_eq!(restore.contents, contents);
        let restored = restore.apply(&paths).unwrap();
        assert_eq!(restored, settings);
        assert_eq!(snapshot(&paths), before);
        assert_eq!(Settings::load(&paths.settings()).unwrap(), settings);
        assert_eq!(crate::signing::certificate(&paths).unwrap(), certificate);
    }

    #[test]
    fn encrypted_round_trip() {
        let (_dir, paths) = setup();
        let settings = populate(&paths);
        let before = snapshot(&paths);
        let (data, _) = export(&paths, &settings, Some("correct horse")).unwrap();
        assert!(is_encrypted(&data));

        assert!(read(&data, None).err().unwrap().to_string().contains("passphrase"));
        assert_eq!(read(&data, Some("wrong")).err().unwrap().to_string(), "Wrong passphrase.");

        wipe(&paths);
        read(&data, Some("correct horse")).unwrap().apply(&paths).unwrap();
        assert_eq!(snapshot(&paths), before);
    }

    #[test]
    fn import_replaces_accounts_as_a_whole() {
        let (_dir, paths) = setup();
        let settings = populate(&paths);
        let (data, _) = export(&paths, &settings, None).unwrap();
        std::fs::write(paths.accounts_dir().join("stray.json"), b"x").unwrap();
        read(&data, None).unwrap().apply(&paths).unwrap();
        assert!(!paths.accounts_dir().join("stray.json").exists());
        assert!(paths.accounts_dir().join("42/home.json").exists());
    }

    /// The archive with each entry renamed, plus empty `extra` entries.
    fn rezip(data: &[u8], prefix: &str, extra: &[&str]) -> Vec<u8> {
        let mut old = zip::ZipArchive::new(Cursor::new(data)).unwrap();
        let mut new = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        if !prefix.is_empty() {
            new.add_directory(prefix, options).unwrap();
        }
        for index in 0..old.len() {
            let mut file = old.by_index(index).unwrap();
            let name = format!("{prefix}{}", file.name().unwrap());
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            new.start_file(name, options).unwrap();
            new.write_all(&bytes).unwrap();
        }
        for name in extra {
            new.start_file(*name, options).unwrap();
        }
        new.finish().unwrap().into_inner()
    }

    #[test]
    fn accepts_a_backup_zipped_again_in_a_folder() {
        let (_dir, paths) = setup();
        let settings = populate(&paths);
        let before = snapshot(&paths);
        let (data, contents) = export(&paths, &settings, None).unwrap();
        let data = rezip(&data, "hd-mobile-backup-2026-12-26/", &[]);

        wipe(&paths);
        let restore = read(&data, None).unwrap();
        assert_eq!(restore.contents, contents);
        restore.apply(&paths).unwrap();
        assert_eq!(snapshot(&paths), before);
    }

    #[test]
    fn rejects_unknown_and_escaping_entries() {
        let (_dir, paths) = setup();
        let settings = populate(&paths);
        let (data, _) = export(&paths, &settings, None).unwrap();
        for (prefix, extra, expected) in [
            ("", "other.txt", "unexpected entry"),
            ("folder/", "folder/other.txt", "unexpected entry"),
            ("", "server/accounts/../../x", "unsafe entry"),
            ("folder/", "folder/server/accounts/../../../x", "unsafe entry"),
        ] {
            let error = read(&rezip(&data, prefix, &[extra]), None).err().unwrap();
            assert!(error.to_string().contains(expected), "{extra}: {error}");
        }
    }

    #[test]
    fn rejects_foreign_and_damaged_files() {
        assert!(read(b"not a zip", None).is_err());
        // A zip with an entry this app never writes.
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        zip.start_file("../evil", zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(b"x").unwrap();
        let data = zip.finish().unwrap().into_inner();
        assert!(read(&data, None).is_err());
    }

    #[test]
    fn rejects_a_keystore_with_the_wrong_password() {
        let (_dir, paths) = setup();
        let settings = populate(&paths);
        std::fs::write(paths.signing_password(), b"not-the-password").unwrap();
        let (data, _) = export(&paths, &settings, None).unwrap();
        let error = read(&data, None).err().unwrap();
        assert!(format!("{error:#}").contains("does not open"));
    }
}
