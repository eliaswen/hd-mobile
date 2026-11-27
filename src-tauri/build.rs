//! Records the versions of the three hd-* crates from Cargo.lock, so the
//! Updates screen can show them and compare them with what setup recorded.

use std::path::Path;

fn main() {
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let text = std::fs::read_to_string(&lock).unwrap_or_default();
    for (name, var) in [
        ("hd-patcher", "HD_PATCHER_VERSION"),
        ("hd-dumper", "HD_DUMPER_VERSION"),
        ("hd-server", "HD_SERVER_VERSION"),
    ] {
        let version = locked_version(&text, name).unwrap_or_else(|| "unknown".into());
        println!("cargo:rustc-env={var}={version}");
    }
    tauri_build::build()
}

/// The `version` of the `[[package]]` called `name` in a Cargo.lock.
fn locked_version(lock: &str, name: &str) -> Option<String> {
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == format!("name = \"{name}\"") {
            let next = lines.next()?.trim();
            return next
                .strip_prefix("version = \"")
                .and_then(|v| v.strip_suffix('"'))
                .map(str::to_string);
        }
    }
    None
}
