//! The game's own files, dumped from the APK for hd-server's content updates,
//! and the user's edits of them.
//!
//! The dump in `Paths::client_assets_dir` is never changed: the server checks
//! it against the game's manifest and serves it to restore a reverted file.
//! An edited file is a copy in `Paths::asset_edits_dir`, under the same name,
//! which the server delivers instead. Edits survive a new dump.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use serde::Serialize;

use crate::paths::Paths;
use crate::settings::write_atomic;

const BOM: char = '\u{feff}';

/// A file the editor can open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AssetFile {
    /// Path in the game's manifest, `/`-separated.
    pub name: String,
    pub size: u64,
    pub edited: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AssetText {
    pub text: String,
    pub edited: bool,
}

fn manifest(paths: &Paths) -> PathBuf {
    paths.client_assets_dir().join("fingerprint.json")
}

/// Whether the game's files were dumped. Setups from before hd-mobile did so
/// have none until the resources are generated again.
pub fn available(paths: &Paths) -> bool {
    manifest(paths).is_file()
}

fn is_json(name: &str) -> bool {
    name.ends_with(".json")
}

/// The text files the game accepts updates for: those in its manifest.
fn editable(paths: &Paths) -> Result<Vec<String>> {
    let path = manifest(paths);
    let data = std::fs::read(&path).with_context(|| format!("reading {}", path.display()))?;
    let manifest: serde_json::Value = serde_json::from_slice(&data).context("the game's file manifest is damaged")?;
    let files = manifest["files"]
        .as_array()
        .context("the game's file manifest lists no files")?;
    Ok(files
        .iter()
        .filter_map(|file| file["file"].as_str())
        .filter(|name| name.ends_with(".csv") || is_json(name))
        .filter(|name| Path::new(name).components().all(|c| matches!(c, Component::Normal(_))))
        .map(str::to_string)
        .collect())
}

pub fn list(paths: &Paths) -> Result<Vec<AssetFile>> {
    let mut files = Vec::new();
    for name in editable(paths)? {
        let original = paths.client_assets_dir().join(&name);
        let edit = paths.asset_edits_dir().join(&name);
        let edited = edit.is_file();
        // The manifest also names files that the APK does not have.
        if let Ok(metadata) = std::fs::metadata(if edited { edit } else { original }) {
            files.push(AssetFile {
                name,
                size: metadata.len(),
                edited,
            });
        }
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

/// The original and the edit of `name`, which must be an editable file.
fn locate(paths: &Paths, name: &str) -> Result<(PathBuf, PathBuf)> {
    ensure!(editable(paths)?.iter().any(|n| n == name), "{name} is not an editable game file");
    Ok((paths.client_assets_dir().join(name), paths.asset_edits_dir().join(name)))
}

fn read_text(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

/// The current text of `name`, as [`to_editor`] shows it.
pub fn read(paths: &Paths, name: &str) -> Result<AssetText> {
    let (original, edit) = locate(paths, name)?;
    let edited = edit.is_file();
    let text = read_text(if edited { &edit } else { &original })?;
    Ok(AssetText {
        text: to_editor(name, &text),
        edited,
    })
}

/// Save the editor's `text` as the edit of `name`. Text equal to the original
/// removes the edit. Returns whether the file is now an edited one.
pub fn save(paths: &Paths, name: &str, text: &str) -> Result<bool> {
    let (original, edit) = locate(paths, name)?;
    let original = read_text(&original)?;
    check(name, &original, text)?;
    if from_editor(name, &original, &to_editor(name, &original)) == from_editor(name, &original, text) {
        revert(paths, name)?;
        return Ok(false);
    }
    write_atomic(&edit, from_editor(name, &original, text).as_bytes())?;
    Ok(true)
}

/// Remove the edit of `name`, so the server delivers the original again.
pub fn revert(paths: &Paths, name: &str) -> Result<()> {
    let (_, edit) = locate(paths, name)?;
    match std::fs::remove_file(&edit) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(e).with_context(|| format!("removing {}", edit.display()))
        }
        _ => Ok(()),
    }
}

/// The server's content updates: the dumped files with the edits on top.
/// `None` when there is no dump.
pub fn updates(paths: &Paths) -> Result<Option<hd_server::ContentUpdateOptions>> {
    if !available(paths) {
        return Ok(None);
    }
    let files = editable(paths)?
        .into_iter()
        .map(|name| {
            let edit = paths.asset_edits_dir().join(&name);
            (name, edit)
        })
        .filter(|(_, edit)| edit.is_file())
        .collect();
    Ok(Some(hd_server::ContentUpdateOptions {
        assets_dir: paths.client_assets_dir(),
        files,
        ..Default::default()
    }))
}

/// A file's text for the editor: `\n` line ends, no byte order mark, and JSON
/// indented, since the game ships it as one line of up to 380 KB.
fn to_editor(name: &str, text: &str) -> String {
    let text = text.trim_start_matches(BOM).replace("\r\n", "\n");
    if is_json(name) { indent_json(&text) } else { text }
}

/// The reverse of [`to_editor`], in the original file's format.
fn from_editor(name: &str, original: &str, text: &str) -> String {
    let mut text = text.replace("\r\n", "\n");
    if is_json(name) {
        return compact_json(&text);
    }
    if original.contains("\r\n") {
        text = text.replace('\n', "\r\n");
    }
    if original.starts_with(BOM) {
        text.insert(0, BOM);
    }
    text
}

/// Refuse text the game could not read, which can stop it from starting.
fn check(name: &str, original: &str, text: &str) -> Result<()> {
    if is_json(name) {
        serde_json::from_str::<serde::de::IgnoredAny>(text).context("This is not valid JSON")?;
    } else if check_csv(original).is_ok() {
        // A few originals do not follow the rules themselves.
        check_csv(text)?;
    }
    Ok(())
}

/// Every quote must be closed, and no row may have more cells than the header.
fn check_csv(text: &str) -> Result<()> {
    let (mut quoted, mut cells, mut header) = (false, 1, None);
    let (mut line, mut row_line) = (1, 1);
    for c in text.chars().chain(['\n']) {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => cells += 1,
            '\n' if !quoted => {
                let columns = *header.get_or_insert(cells);
                if cells > columns {
                    bail!("The row at line {row_line} has {cells} cells, but the table has {columns} columns.");
                }
                cells = 1;
                line += 1;
                row_line = line;
            }
            '\n' => line += 1,
            _ => {}
        }
    }
    ensure!(!quoted, "The row at line {row_line} has a quote (\") that is never closed.");
    Ok(())
}

/// Drop the whitespace between JSON tokens. Tokens stay as written.
fn compact_json(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut string, mut escaped) = (false, false);
    for c in text.chars() {
        if string {
            string = escaped || c != '"';
            escaped = !escaped && c == '\\';
        } else if c.is_ascii_whitespace() {
            continue;
        } else {
            string = c == '"';
        }
        out.push(c);
    }
    out
}

/// Put every JSON item on its own indented line. Tokens stay as written.
fn indent_json(text: &str) -> String {
    let compact = compact_json(text);
    let mut out = String::with_capacity(compact.len() * 2);
    let (mut string, mut escaped, mut depth) = (false, false, 0usize);
    let new_line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.extend(std::iter::repeat_n("  ", depth));
    };
    let mut chars = compact.chars().peekable();
    while let Some(c) = chars.next() {
        if string {
            string = escaped || c != '"';
            escaped = !escaped && c == '\\';
            out.push(c);
            continue;
        }
        match c {
            '{' | '[' => {
                out.push(c);
                if let Some(close) = chars.next_if(|next| matches!(next, '}' | ']')) {
                    out.push(close);
                } else {
                    depth += 1;
                    new_line(&mut out, depth);
                }
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                new_line(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                new_line(&mut out, depth);
            }
            ':' => out.push_str(": "),
            _ => {
                string = c == '"';
                out.push(c);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CSV: &str = "Name,Text\r\nString,String\r\nA,\"x, y\"\r\n";
    const JSON: &str = r#"{"a":[1,2.50],"b":{},"c":"x: \"{, }\" \\"}"#;

    fn setup() -> (tempfile::TempDir, Paths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let root = paths.client_assets_dir();
        for (name, data) in [("data/a.csv", CSV), ("data/b.json", JSON), ("data/unlisted.csv", CSV), ("sc/x.sc", "")] {
            std::fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
            std::fs::write(root.join(name), data).unwrap();
        }
        let names = ["data/b.json", "data/a.csv", "sc/x.sc", "data/missing.csv", "../evil.csv"];
        let files: Vec<_> = names.iter().map(|n| serde_json::json!({"file": n, "sha": ""})).collect();
        std::fs::write(manifest(&paths), serde_json::json!({ "files": files }).to_string()).unwrap();
        (dir, paths)
    }

    #[test]
    fn lists_the_text_files_of_the_manifest() {
        let (_dir, paths) = setup();
        let names: Vec<_> = list(&paths).unwrap().into_iter().map(|f| f.name).collect();
        assert_eq!(names, ["data/a.csv", "data/b.json"]);
        for name in ["data/unlisted.csv", "sc/x.sc", "../evil.csv", "fingerprint.json"] {
            assert!(read(&paths, name).is_err(), "{name}");
            assert!(save(&paths, name, "x").is_err(), "{name}");
        }
    }

    #[test]
    fn an_edit_is_a_copy_the_server_gets() {
        let (_dir, paths) = setup();
        let text = read(&paths, "data/a.csv").unwrap();
        assert_eq!(text, AssetText { text: CSV.replace("\r\n", "\n"), edited: false });

        assert!(save(&paths, "data/a.csv", &text.text.replace("x, y", "z")).unwrap());
        let edit = paths.asset_edits_dir().join("data/a.csv");
        assert_eq!(std::fs::read_to_string(&edit).unwrap(), "Name,Text\r\nString,String\r\nA,\"z\"\r\n");
        assert_eq!(std::fs::read_to_string(paths.client_assets_dir().join("data/a.csv")).unwrap(), CSV);
        assert!(read(&paths, "data/a.csv").unwrap().edited);
        assert!(list(&paths).unwrap()[0].edited);

        let updates = updates(&paths).unwrap().unwrap();
        assert_eq!(updates.assets_dir, paths.client_assets_dir());
        assert_eq!(updates.files.into_iter().collect::<Vec<_>>(), [("data/a.csv".to_string(), edit.clone())]);

        // Typing the original back removes the edit, as does a revert.
        assert!(!save(&paths, "data/a.csv", &text.text).unwrap());
        assert!(!edit.exists());
        revert(&paths, "data/a.csv").unwrap();
    }

    #[test]
    fn json_is_indented_for_editing_and_saved_compact() {
        let (_dir, paths) = setup();
        let text = read(&paths, "data/b.json").unwrap().text;
        assert_eq!(text, "{\n  \"a\": [\n    1,\n    2.50\n  ],\n  \"b\": {},\n  \"c\": \"x: \\\"{, }\\\" \\\\\"\n}");
        assert!(!save(&paths, "data/b.json", &text).unwrap());
        assert!(save(&paths, "data/b.json", &text.replace("2.50", "3")).unwrap());
        assert_eq!(
            std::fs::read_to_string(paths.asset_edits_dir().join("data/b.json")).unwrap(),
            JSON.replace("2.50", "3")
        );
        assert!(save(&paths, "data/b.json", "{").is_err());
    }

    #[test]
    fn broken_tables_are_refused() {
        assert!(check_csv("a,b\n1,\"x\ny, \"\"z\"\"\"\n\n1").is_ok());
        assert!(check_csv("a,b\n1,\"x\n").unwrap_err().to_string().contains("line 2"));
        assert!(check_csv("a,b\n\"x\ny\",1\n1,2,3\n").unwrap_err().to_string().contains("line 4"));
    }

    #[test]
    fn a_byte_order_mark_is_kept() {
        let original = "\u{feff}a\r\nb";
        assert_eq!(to_editor("x.csv", original), "a\nb");
        assert_eq!(from_editor("x.csv", original, "a\nb"), original);
    }

    #[test]
    fn no_dump_means_no_updates() {
        let paths = Paths::new("/nonexistent", "/nonexistent");
        assert!(!available(&paths));
        assert!(updates(&paths).unwrap().is_none());
    }

    /// Every editable file of a real dump survives the editor unchanged, and
    /// the server accepts an edit:
    /// `HD_APK=/path/to/hayday.apk cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "needs a real APK via HD_APK"]
    async fn the_server_takes_an_edited_real_dump() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let apk = std::env::var_os("HD_APK").expect("set HD_APK to a Hay Day build-1598 APK");
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("files"), dir.path().join("cache"));
        let sink: crate::steps::Sink = std::sync::Arc::new(|_| {});
        crate::steps::resources(&paths, Path::new(&apk), &mut crate::steps::Forward::new("resources", sink)).unwrap();

        let files = list(&paths).unwrap();
        assert!(files.len() > 200, "{} files", files.len());
        for file in &files {
            let text = read(&paths, &file.name).unwrap().text;
            assert!(!save(&paths, &file.name, &text).unwrap(), "{} changed", file.name);
        }

        let name = "localization/texts.csv";
        let edited = read(&paths, name).unwrap().text.replacen("Wheat", "Edited wheat", 1);
        assert!(save(&paths, name, &edited).unwrap());
        let mut options = crate::server::server_options(&paths, &Default::default());
        options.updates = updates(&paths).unwrap();
        options.http_listen = "127.0.0.1:0".into();
        options.game_listen = "127.0.0.1:0".into();
        let server = hd_server::Server::start(options).await.unwrap();
        let get = async |path: String| {
            let mut stream = tokio::net::TcpStream::connect(server.http_addr()).await.unwrap();
            stream.write_all(format!("GET {path} HTTP/1.1\r\n\r\n").as_bytes()).await.unwrap();
            let mut response = Vec::new();
            stream.read_to_end(&mut response).await.unwrap();
            String::from_utf8_lossy(&response).into_owned()
        };
        let settings = get("/env_settings".into()).await;
        assert!(settings.contains("/content/"), "{settings}");
        server.stop().await.unwrap();
    }
}
