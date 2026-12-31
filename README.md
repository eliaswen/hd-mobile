# hd-mobile

An Android app that lets one person play *Hay Day* **1.43.150 (build 1598)**
against a private server running on the same phone. It patches the APK you
supply, installs the patched game, and runs
[hd-server](https://github.com/eliaswen/hd-server) in the background, all on
the phone, with no computer needed after the app is installed.

This is a research and preservation project for sideloading only. It is
**not affiliated with, endorsed by or sponsored by Supercell**, and it
contains no part of the game. Read the [legal notice](LEGAL.md) before using
it.

## What it does

1. **Setup wizard.** Each step is remembered across restarts and can be
   redone later.
   1. *Pick the APK* with the system file picker (the step links to the
      APKMirror downloads for your device). The app checks that it is
      Hay Day 1.43.150 (build 1598) with a game library for one of this
      device's ABIs. Split APKs (`.apks`, `.xapk`) are not supported.
   2. *Generate resources*: [hd-dumper](https://github.com/eliaswen/hd-dumper)
      extracts the server's data tables and the game's own files (about
      110 MB) from the APK.
   3. *Patch*: [hd-patcher](https://github.com/eliaswen/hd-patcher) points
      the game at `127.0.0.1`, embeds the server's key, renames the app to
      *Hay Day 1.43.150* (`com.supercell.hayday.v1_43_150`) and signs the APK
      with a key that belongs to this install.
   4. *Allow installs*: Android's "Install unknown apps" switch for this
      app, shown with a drawing of the screen for the phone's skin (stock
      Android, Samsung, Xiaomi, OPPO/OnePlus/realme or Android 6 and 7).
   5. *Install* through Android's package installer. Before it opens, a
      pop-up shows the installer's prompt and Google Play Protect's block
      dialog and what to tap. The original Hay Day can stay installed. A
      patched one signed with another key must be uninstalled first, through
      the system's own dialog, which deletes its local data; the app never
      uninstalls anything silently.
2. **Home**: one Play/Stop button for the server, its status, whether the
   installed game is the patched one, and an *Open Hay Day* button. With
   *Open Hay Day on Play* (Settings) the game opens as soon as the server is up.
3. **Log**: the app's and the server's log, with a level filter and export.
4. **Settings**: tap a tile to manage farms, snapshots, storage, updates,
   backups, telemetry or server preferences. The server panel
   includes language, idle auto-stop, captures, logging and starting balances.

## Install

Download `hd-mobile-<version>.apk` from the
[releases](https://github.com/eliaswen/hd-mobile/releases) and install it
(allow your browser or file manager to install unknown apps). It needs
Android 6.0 (API 23) or newer, on arm64-v8a, armeabi-v7a or x86_64.

**On Android 6 to 9**, update *Android System WebView* and *Chrome* in Google
Play first. The app needs version 94 or newer; with an older one it only shows a
message asking for the update.

**ARMv7 (32-bit ARM) support is experimental.** Setup patches the
`armeabi-v7a` APK, but the patched game may not start or connect.

**Updates.** When it starts, the app asks GitHub for the latest release and
shows a newer version in a pop-up. *Remind me later* hides the prompt until
next launch. *Skip this version* hides it for that release only. You can still
install it from Settings → Updates. *Download and install* chooses the APK for the architecture currently running hd-mobile (ARM64,
ARMv7 or x86_64). When a matching `.delta` patch is available, it downloads
only that patch and reconstructs the new signed APK from the installed app.
The patch and reconstructed APK are checked against GitHub's SHA-256 digests
before installation. If the patch cannot be used or fails, the app downloads
the full APK for its architecture; releases without that APK use the universal
one. The button shows the planned download size; a fallback can be larger.
Stop the server first, and open the app again afterwards. *View on GitHub*
opens the release page instead. Turn *Check for updates* off in Settings →
Updates to stop the automatic check; *Check now* still works.

On Android, enable *Download updates automatically* in the same panel to
download and verify new releases in the background when the app starts.
It is off by default, respects skipped versions, and needs automatic checks
enabled. You can keep using the app while it downloads. Installation still
requires your approval. The app does not schedule downloads while closed.

Each release keeps `hd-mobile-<version>.apk` as the universal download and also
provides `-arm64-v8a.apk`, `-armeabi-v7a.apk` and `-x86_64.apk` versions. All
four are standalone installable APKs. **`.delta` files are update data for the
app, not APKs to install manually.**

Delta updates require an installed version containing this updater. The first
upgrade to that version still downloads a full APK. Patches cover the previous
published release's universal and matching architecture APKs; older, modified
or split installations receive a full APK. Patching reduces network transfer,
but still requires temporary space for the patch and complete new APK.

**After every update of hd-mobile, setup has to run again**: the app generates
the resources and patches and installs the game again. Your farm is kept. The
original Hay Day APK is kept in private app storage across updates and cache
clears. If Android already removed the old cached copy, pick it once more.
The server only accepts games patched by the hd-patcher
version in the installed app.

You also need the Hay Day 1.43.150 (build 1598) APK, as a single `.apk`, for
your device's ABI: `arm64-v8a` for almost every phone, `armeabi-v7a` for
32-bit ARM devices, or `x86` for x86 emulators that run 32-bit apps.

After an upgrade, dots mark new features in Settings. Open a highlighted
section to clear its dot. The Settings tab dot clears when you've visited
all of them.

When the bundled hd-server version increases, its release summary appears
first in Settings' new features box. Close the summary to mark it as read.
The app loads it from the matching GitHub release and caches it for offline
reading; if it cannot load, use the GitHub link or retry. Existing installs
without a recorded server version see it on their next app upgrade.

**Farm profiles.** Stop the server to create, select, duplicate or archive a
farm in Settings. A profile label is local to hd-mobile; it does not change
your farm's in-game name. Press Play to start the selected farm. Switching
profiles does not require reinstalling the game or changing signing keys.

**Storage.** Settings → Storage shows how much space saves, game files,
APKs, captures and snapshots use. Expand a category for its breakdown. The
total counts each file once. Cleanup asks for confirmation before removing
update downloads or, with the server stopped, connection captures. To move your farms
between JSON and SQLite, stop the server and choose the destination format.
The app makes a safety snapshot before converting saves. If the destination
already contains a different set of farms, migration stops rather than
replacing them.

**Local snapshots.** Turn automatic backups on or off in Settings → Backup.
By default, hd-mobile saves a recovery copy after a
clean server shutdown, including idle stops. It keeps up to five snapshots
within a combined 256 MiB budget. Change these limits or turn off stop
snapshots in Settings. Restore and storage migration still require a safety
snapshot. Restoring replaces **all farms**, keys and settings together, not
just the active farm. Allow space for both the selected snapshot and the
safety copy. Snapshots are unencrypted in app-private storage and disappear
if you uninstall hd-mobile or clear its data. They are not a substitute for
an export saved outside the app.

**Back up after setup** (Settings → Backup). The patched game is signed with a
key created by this install, and the server has a key of its own. If you
reinstall hd-mobile or clear its data without a backup, both keys are new:
the game must be uninstalled (losing its local data), patched and installed
again, and the server's accounts are gone. A backup holds both keys, the
keystore password, the accounts and the settings, optionally encrypted with a
passphrase. It covers both storage kinds and needs the server stopped. To
restore on a fresh install, import the backup before running setup.

**Android Auto Backup** is separate from manual exports. If enabled on your
phone, Android can back up the signing key and password, server key, settings
and accounts to your backup provider or transfer them to a new device. It
skips APKs, game resources, edits and captures. If all the accounts won't fit
in the cloud budget (up to 25 MB, including overhead), the app leaves them
out rather than backing up part of a farm. Keep a manual export too.

## Telemetry

The embedded server sends telemetry by default. Reports include a random
installation ID, device and version information, server settings, play
statistics and errors. Failures can include game message contents even when
local captures are off. See [what is sent](LEGAL.md#telemetry).

To opt out, turn off **Settings → Other → Telemetry** and confirm. If the server is
running, stop it and start it again for the change to take effect.

## Languages

The app has the languages Hay Day has: English, Arabic, Chinese (simplified and
traditional), Danish, Dutch, Finnish, French, German, Indonesian, Italian,
Japanese, Korean, Malay, Norwegian, Portuguese (Brazil), Russian, Spanish,
Swedish, Thai, Turkish and Vietnamese. It follows the phone's language; Settings
→ Language picks another one. The log, technical error details and the output of
hd-patcher and hd-dumper stay in English.

The translations were written by AI. Corrections are welcome: each language is
one file in [`src/lib/i18n`](src/lib/i18n), with the same keys as
[`en.ts`](src/lib/i18n/en.ts). `npm run check` finds missing keys, and
`npm test` finds lost values and markup. A new language also needs an entry in
[`index.svelte.ts`](src/lib/i18n/index.svelte.ts). Rust sends the UI message keys
([`message.rs`](src-tauri/src/message.rs)), never translated text.

## How it works

Everything runs in one Android process:

- **Rust does all the work.** The Tauri backend in [`src-tauri`](src-tauri)
  links hd-patcher, hd-dumper and hd-server as libraries. Patching and
  dumping run on blocking threads and report progress to the UI as events;
  the server runs on Tauri's Tokio runtime.
- **A thin Kotlin plugin** in
  [`plugins/tauri-plugin-hd-android`](plugins/tauri-plugin-hd-android)
  reaches the Android APIs that have no Rust route: a foreground service
  (type `specialUse`) that keeps the process alive while the server runs,
  the `PackageInstaller` session and the uninstall dialog, the installed
  game's signing certificate, and `Build.SUPPORTED_ABIS`. It makes no
  decisions. Files are picked and saved with the Tauri dialog and fs plugins.
- **The game talks to the server over loopback.** It is patched with host
  `127.0.0.1`, game port **9339**, bootstrap URL `http://127.0.0.1:8080`,
  the server's public key, and the local-range filter disabled. The arm64
  client always uses port 9339, so both ports are fixed; if another app
  holds one of them, the server does not start and says so.
- **The game's files come from the server.** hd-server serves the files dumped
  from the APK as its managed content updates. The Game files editor is a work
  in progress and cannot be opened in this build. Existing edits remain in
  `files/server/asset-edits/`; the originals in `files/server/client-assets/`
  are unchanged.
- **Farm profiles.** In hd-mobile mode the server signs every client into the
  selected farm, regardless of the ID and token the game presents. Existing
  installs default to account 1. Only one game can play at a time; a second
  connection displaces the first. Reinstalling the game does not erase farms.
- **Storage** is app-private: `files/server/` holds the server's resources,
  accounts and key; `files/signing.p12` the signing keystore, whose random
  password is in `files/signing.password`; `files/settings.json` the settings
  and what each setup step recorded (versioned, with migrations). The original
  APK is stored at `files/picked.apk`. The patched APK stays in cache only
  until setup finishes.
- **Logging**: one `tracing` subscriber feeds a ring buffer of the last 5000
  lines, which the Log tab streams, and logcat (tag `hd-mobile`).

## Limits

- Profile changes and save migration require a stopped server. A profile
  copy has its own identity and does not inherit social membership or turn
  history. Archiving hides a farm; it does not free storage.
- Edited game files only change the game. The server replays the farm with the
  original tables, so changed prices, times or levels cause a desync. Edits are
  not part of a backup.
- Five high-resolution textures that the game downloads on demand
  (`sc/*_highres_tex.sc`) are not in the APK, so the server cannot provide them.
- Only Hay Day 1.43.150 (build 1598), single APKs. Patching: arm64-v8a, x86
  and, experimentally, armeabi-v7a.
- The server is [experimental](https://github.com/eliaswen/hd-server#readme);
  see its documentation for what gameplay works.
- Android may still stop the app under heavy memory pressure, even with the
  foreground service. Android 13+ asks for permission to show the server's
  notification; the server runs either way.
- On Android 14 and newer, Google Play Protect may block the patched game as
  "built for an older version of Android" (Hay Day 1.43.150 targets API 28).
  *More details → Install anyway* installs it; the install step says so.

## Build

Requirements: Rust (stable, with the `aarch64-linux-android`,
`armv7-linux-androideabi` and `x86_64-linux-android` targets), Node 22, a JDK (17 or newer), the Android
SDK and an NDK (r28 or newer, for 16 KiB page alignment).

```sh
npm ci
export ANDROID_HOME=~/Android/Sdk NDK_HOME=~/Android/Sdk/ndk/<version>
npm run tauri -- android build --apk --target aarch64 --target armv7 --target x86_64
```

The universal APK is written to
`src-tauri/gen/android/app/build/outputs/apk/universal/release/`. Without a
release key (below) it is unsigned. To also build the three standalone APKs,
run the same command with `--split-per-abi`; their output directories are
`arm64/release/`, `arm/release/` and `x86_64/release/` beside `universal/release/`.
For UI work, `npm run tauri dev` runs the
app on the desktop, where the Android-only actions report "This only works on
Android".

Tests and checks:

```sh
cargo test --workspace
cargo clippy --workspace --all-targets
cargo build --package hd-apk-delta --locked
PATH="$PWD/target/debug:$PATH" python3 -m unittest discover -s scripts -p 'test_*.py'
npm run check
npm run lint
npm test
```

The Rust tests cover the setup state transitions, settings migration, the
backup round trip (plain and encrypted), the idle-stop timer, the update check
and download, and the install
flow against a mock of the Android side.

Settings → Updates shows the versions of hd-mobile and its bundled tools.
Dependencies are configured in [`src-tauri/Cargo.toml`](src-tauri/Cargo.toml).

## Release signing

Pushing a commit whose subject is `Release x.y.z` (with that version in both
`src-tauri/Cargo.toml` and `package.json`) makes the
[workflow](.github/workflows/ci.yml) build, sign and publish the APK. Users
can only update hd-mobile in place if every release is signed with the same
key, so create it once and keep a copy somewhere safe:

```sh
keytool -genkeypair -keystore hd-mobile-release.jks -alias hd-mobile \
  -keyalg RSA -keysize 4096 -validity 10000
```

Then add these repository secrets (Settings → Secrets and variables →
Actions):

| Secret | Value |
| --- | --- |
| `ANDROID_KEYSTORE_BASE64` | `base64 -w0 hd-mobile-release.jks` |
| `ANDROID_KEYSTORE_PASSWORD` | the keystore password |
| `ANDROID_KEY_ALIAS` | `hd-mobile` |
| `ANDROID_KEY_PASSWORD` | the key password (if different from the keystore's) |

To sign a local build, create `src-tauri/gen/android/keystore.properties`
(it is git-ignored):

```properties
storeFile=/absolute/path/to/hd-mobile-release.jks
storePassword=...
keyAlias=hd-mobile
keyPassword=...
```

This key signs hd-mobile itself. The key the app signs the *game* with is
different: it is created on the phone and lives only in the app's storage
and your backups.

## Resource-backed integration tests

The normal `cargo test --workspace --locked` suite does not require game
files. Four farm-management and save-migration integration tests need the
resources generated by hd-dumper from a supported game APK. Run them with:

```sh
HD_RESOURCES=/absolute/path/to/resources cargo test --workspace --locked -- --ignored --skip assets::tests::the_server_takes_an_edited_real_dump
```

All four tests use the same resource directory and write their accounts and
snapshots only to temporary test directories. The separate ignored asset
editing test requires the original APK through `HD_APK`.

## Release update artifacts

CI builds both universal and per-architecture APKs with the same package,
version and signing key. It downloads the previous stable release's APKs and
uses the workspace's `hd-apk-delta` tool to generate BSDIFF40 patches. Every
patch is applied locally and must reproduce the new signed APK byte for byte.
Patches saving less than 10% over the corresponding full APK are omitted.

A patch is named
`hd-mobile-<new-version>-<abi>-from-<source-sha256>.delta`. The source digest
identifies the exact installed APK, including whether it was universal or
specific to an architecture. The updater gets the patch and target APK digests
from GitHub's release assets; it does not trust a version number alone.

To reproduce delta generation with downloaded previous-release APKs in
`previous/` and the four new signed APKs in `dist/`:

```sh
cargo build --package hd-apk-delta --release --locked
PATH="$PWD/target/release:$PATH" python3 scripts/release_deltas.py previous dist <version>
```

A release always includes full APKs, even if no useful delta can be generated.
Checksum files cover APKs and deltas. Release notes explain which files users
can install and which files the updater handles automatically.

## AI Usage

This project was almost exclusively written by AI, including code, comments and
documentation. I reviewed everything, but since some people are uncomfortable
with AI-written code, I'm pointing it out.

### Details

- AI: helped with the app, the Kotlin plugin, tests, documentation and
  translations
- Human: specification, review and testing

## License

[MIT](LICENSE)
