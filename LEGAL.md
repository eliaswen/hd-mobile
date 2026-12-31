# Legal notice

This project is provided for interoperability, research and preservation, and
comes with no warranty (see [LICENSE](LICENSE)).

You are responsible for complying with the laws that apply to you, including
copyright, the software's terms of service, and rules on circumventing
technical protection measures. In particular:

- Only use it with an APK you are entitled to use.
- Do not use it to access services you are not authorized to use.
- Do not use it to obtain paid content without paying.
- Do not use it against a third party's servers.

## Telemetry

By default, hd-server sends periodic reports to the project's telemetry
service to help diagnose errors and improve compatibility. Reports include:

- A persistent random installation ID, report ID, timestamps, software
  versions, server configuration and device details such as OS, CPU
  architecture and memory.
- Account and connection counts, and per-player statistics such as level,
  account age, session count, play time, turns and failures.
- Error details and, for some failures, samples and connection traces that
  can include decrypted game messages and farm data. The server omits the
  bodies of Login and LoginOk messages, which carry account tokens.

Telemetry is independent of local capture logging and Android backup. To
prevent reports, disable **Settings → Other → Telemetry** before starting the server.
If it is already running, restart it after changing the setting.

## Sideload only

hd-mobile is distributed only as an APK to sideload. It is not published on
Google Play or any other store, and must not be.

The app contains no part of Hay Day. You supply the game's APK yourself, from
a copy you are entitled to use; the app does not download, host or share it.
The patched game it produces stays on your own device. Do not distribute
patched APKs.

## Supercell Terms of Service

This project is not affiliated with, endorsed by or sponsored by Supercell.
Using it is not compatible with the
[Supercell Terms of Service](https://supercell.com/en/terms-of-service/), which
prohibit reverse engineering and modifying the game client, among other things.
Using a patched client may lead Supercell to suspend or terminate your account
and may expose you to other remedies under those terms. Using it is entirely at
your own risk.

To limit that risk, do not use a patched client with your original Supercell
account, and do not connect it to Supercell's own servers. The app patches the
game to talk only to the server running on the same phone. Always read the
current terms yourself, as they may change.

"Hay Day" and "Supercell" are trademarks of their respective owners and are
used here only to describe what this app is compatible with. The app does not
use their logos, artwork or branding.

## Cheating

This project is not a cheating tool and must not be used as one. It only
redirects the client to a server running on your own phone. It does not change
game logic, grant resources or give any advantage on Supercell's official
servers. The starting cash and diamonds settings only apply to accounts on that
local server.

You must not use it, or anything derived from it, to:

- cheat, exploit or gain an unfair advantage in the official game or its
  community;
- disrupt, overload or attack Supercell's servers or other players;
- bypass anti-cheat, anti-tamper or other protection measures on services you
  do not operate.

The client's integrity check is only modified on ARM64, and only so that the
redirected client can talk to your own server (see
[hd-patcher](https://github.com/eliaswen/hd-patcher#what-it-changes)). Do not
use that modification for any other purpose.

## French regulation

In France, Article L122-6-1 IV of the Intellectual Property Code allows reverse
engineering for interoperability purposes, provided that the information
obtained is used solely for that purpose and is not disclosed or used for any
other purpose. This project is intended to be used in compliance with that law,
and you are responsible for ensuring that your use complies with all applicable
laws and regulations.
