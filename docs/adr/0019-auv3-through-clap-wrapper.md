---
status: accepted
---

# A macOS AUv3, wrapped by clap-wrapper like the AUv2

Ported from Open Bass Pedalboard's ADR 0073. Some hosts load only AUv3 extensions, and an AUv3 runs out of process, so a crash doesn't take the host down. clap-wrapper v0.18.0, the tag ADR 0012 already pins, wraps a CLAP as an AUv3, so the AUv3 is the same universal CLAP wrapped a second time. No Rust changes.

## What is built

- `au/CMakeLists.txt` adds an appex target, `bitcrusher_auv3`, and a host app, `bitcrusher_auv3_app`, which carries the appex. They exist only with the Xcode generator: clap-wrapper links an appex with no other.
- `au/build-auv3.sh` configures with `-G Xcode` into `target/auv3` and writes `target/bundled/OpenBitcrusher AUv3.app`. It needs Xcode itself. Deployment target macOS 12 by default (`AUV3_DEPLOYMENT_TARGET`), since Xcode 27 refuses anything lower; the AUv2 stays at macOS 11. The script embeds the CLAP in the appex itself and signs from the inside out, since `--deep` would strip the appex's entitlements.
- `au/clap-wrapper-main-thread.patch`, applied to both Audio Units, makes clap-wrapper's thread check answer for AppKit's main thread only. Without it the AUv3 tells nice-plug it is on the main thread when it isn't, nice-plug touches its editor from there, and the extension aborts. Drop it when clap-wrapper or nice-plug handles this.
- `au/auv3.entitlements`: the sandbox (macOS registers only a sandboxed appex) and network client access for the update check (ADR 0017). Unlike the pedalboard, no file-dialog entitlement: this plugin opens no files.
- CI builds the app on the macOS job, registers its extension with `pluginkit` and runs `auval -v aufx Bcr3 Hmlt`. The macOS installer (ADR 0014) gets a fourth choice, Audio Unit v3, which installs the app to `/Applications`.

## Identity

Saved by hosts, so permanent, like ADR 0012's codes:

- An effect (`aufx`) from `Hmlt`, subtype **`Bcr3`**, not the AUv2's `Bcrs`. With shared codes the system would pick one of the two for every saved project, and a project made with the AUv2 could open in the sandboxed AUv3.
- Host app `com.hamelatoire.bitcrusher-auv3`, appex `com.hamelatoire.bitcrusher-auv3.extension`.
- Installer component package `com.hamelatoire.open-bitcrusher.auv3`, beside ADR 0014's.

## Consequences

- In the sandbox, the user presets and the update state live in the extension's container, apart from the other formats.
- Ad-hoc signed like the other formats: the user may need to open the app once from `/Applications` before hosts list the AUv3.
- A clap-wrapper bump now changes two wrappers and has to carry the patch.
- iOS is not built, for the pedalboard's reasons (App Store terms against the GPL, and no UIKit editor).
