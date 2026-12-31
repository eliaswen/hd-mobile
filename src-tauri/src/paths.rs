//! Where the app keeps its files. Everything lives in app-private storage:
//! `files/` for state that must survive, `cache/` for temporary APKs.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Paths {
    /// App-private persistent storage (`/data/user/0/<id>/files` on Android).
    pub files: PathBuf,
    /// App-private cache (`/data/user/0/<id>/cache` on Android).
    pub cache: PathBuf,
}

impl Paths {
    pub fn new(files: impl Into<PathBuf>, cache: impl Into<PathBuf>) -> Self {
        Self {
            files: files.into(),
            cache: cache.into(),
        }
    }

    /// The server's directory, handed to `hd_server::Options::in_dir`.
    pub fn server_dir(&self) -> PathBuf {
        self.files.join("server")
    }

    /// The server's options with every path inside [`Self::server_dir`].
    pub fn server_options(&self) -> hd_server::Options {
        hd_server::Options::in_dir(self.server_dir())
    }

    pub fn resources_dir(&self) -> PathBuf {
        self.server_options().resources_dir
    }

    /// The game's original files, dumped from the APK. See `assets`.
    pub fn client_assets_dir(&self) -> PathBuf {
        self.server_dir().join("client-assets")
    }

    /// The user's edited copies of files in [`Self::client_assets_dir`].
    pub fn asset_edits_dir(&self) -> PathBuf {
        self.server_dir().join("asset-edits")
    }

    pub fn server_key(&self) -> PathBuf {
        self.server_options().key_file
    }

    /// The directory holding the saves: the account index with one directory
    /// per account, and the SQLite database.
    pub fn accounts_dir(&self) -> PathBuf {
        let accounts_file = self.server_options().accounts_file;
        accounts_file
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| self.server_dir().join("data"))
    }

    pub fn signing_keystore(&self) -> PathBuf {
        self.files.join("signing.p12")
    }

    /// The keystore's random password, generated on first use.
    pub fn signing_password(&self) -> PathBuf {
        self.files.join("signing.password")
    }

    pub fn settings(&self) -> PathBuf {
        self.files.join("settings.json")
    }

    /// The original APK persists for future setup runs.
    pub fn picked_apk(&self) -> PathBuf {
        self.files.join("picked.apk")
    }

    /// Copy the legacy cached original without ever replacing a persistent one.
    pub fn migrate_picked_apk(&self) -> std::io::Result<()> {
        let source = self.cache.join("picked.apk");
        let meta = match std::fs::symlink_metadata(&source) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        if !meta.is_file() || self.picked_apk().symlink_metadata().is_ok() { return Ok(()); }
        std::fs::create_dir_all(&self.files)?;
        let mut input = std::fs::File::open(&source)?;
        let mut temp = tempfile::NamedTempFile::new_in(&self.files)?;
        std::io::copy(&mut input, &mut temp)?;
        temp.as_file().sync_all()?;
        match temp.persist_noclobber(self.picked_apk()) {
            Ok(_) => {
                #[cfg(unix)] std::fs::File::open(&self.files)?.sync_all()?;
                std::fs::remove_file(source)?;
                Ok(())
            }
            Err(e) if e.error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
            Err(e) => Err(e.error),
        }
    }

    /// The patched APK, waiting to be installed.
    pub fn patched_apk(&self) -> PathBuf {
        self.cache.join("patched.apk")
    }

    /// A downloaded update of hd-mobile itself. See `update`.
    pub fn update_apk(&self) -> PathBuf {
        self.cache.join("update.apk")
    }

    /// A backup picked for import, waiting for its passphrase.
    pub fn pending_import(&self) -> PathBuf {
        self.cache.join("import.backup")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_original_is_migrated_without_overwriting_existing() {
        let d = tempfile::tempdir().unwrap();
        let paths = Paths::new(d.path().join("files"), d.path().join("cache"));
        std::fs::create_dir_all(&paths.cache).unwrap();
        std::fs::write(paths.cache.join("picked.apk"), b"legacy").unwrap();
        paths.migrate_picked_apk().unwrap();
        assert_eq!(std::fs::read(paths.picked_apk()).unwrap(), b"legacy");
        assert!(!paths.cache.join("picked.apk").exists());
        std::fs::write(paths.cache.join("picked.apk"), b"new legacy").unwrap();
        paths.migrate_picked_apk().unwrap();
        assert_eq!(std::fs::read(paths.picked_apk()).unwrap(), b"legacy");
        assert_eq!(std::fs::read(paths.cache.join("picked.apk")).unwrap(), b"new legacy");
    }

    #[test]
    fn original_apk_is_persistent() {
        let paths = Paths::new("files", "cache");
        assert_eq!(paths.picked_apk(), Path::new("files/picked.apk"));
    }
}
