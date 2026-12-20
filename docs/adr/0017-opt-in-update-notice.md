---
status: accepted
---

# An opt-in update notice in the header

Ported from Open Bass Pedalboard's ADR 0051, which researched the design; this ADR records what Open Bitcrusher took from it.

Nothing told a user that a newer release was out. The editor's header now has an **Updates** menu, beside the preset menu:

- **Off by default.** It runs only once the user ticks **Check for updates**, whose note says what is sent: the IP address (as for any download) and the User-Agent `OpenBitcrusher/<version>`. No identifiers, host name, OS or plugin state.
- **At most once a day**, on a background thread started when the editor opens, never on the audio thread and never in `initialize()`. A failed attempt counts, so an offline machine doesn't retry on every open. Every error is silent.
- **Where the version comes from:** `releases/latest/download/latest.json`, a small file the release job writes beside the downloads (`.github/workflows/build.yml`), so it is published in the same step as the release and isn't subject to the API's 60-per-hour limit. Only on a 404 does it fall back to the GitHub REST API's `releases/latest`.
- **What it shows:** **New version** when a newer, unskipped release exists, with **Open release page**, **Skip this version** and **Dismiss** (this window only). It never downloads or installs anything, and it only opens URLs under `https://github.com/hamelatoire-plugins/open-bitcrusher/`.
- **Where the choice lives:** `update.json` in the per-user data folder (`dirs::data_dir()/open-bitcrusher`), shared by every instance. Not a parameter and not in the session: a privacy choice shouldn't show in automation lanes or change with each project.

The code is `src/update_check.rs`, a copy of the pedalboard's with this repository's URLs, so a fix to one goes to the other. It adds `ureq` 3 (MIT OR Apache-2.0, rustls), GPL-compatible.

## Consequences

- Users who never turn it on make no request.
- Local builds report `0.1.0`, so with the check on they see every release as newer. CI stamps the real version.
- Not verified here: the `releases/latest/download/latest.json` redirect against a real release (the first release with this change is the first check), and the binary-size cost of `ureq`.
