# Open Bitcrusher

A bitcrusher and sample-rate reducer (bit depth with a fractional mode, sample-and-hold by factor or in hertz with jitter, anti-alias and smoothing filters, TPDF dither, mid-tread or mid-rise quantizer, drive, mix, output, DC blocker) in VST3 and CLAP, plus an Audio Unit on macOS, in Rust, built with nice-plug and egui. `README.md` covers the features, how to build it and the release process. `docs/adr/` records why things are the way they are: read the ADR before changing what it covers. An ADR marked `proposed` isn't built on `main`.

## Commands

```sh
cargo test --lib                                # quantizer levels, hold lengths, dither, filters, fades, mix
cargo xtask bundle open_bitcrusher --release    # target/bundled/OpenBitcrusher.vst3 and .clap
cargo run --release --bin bitcrusher-standalone -- --input-device ""
```

Check changes to the editor in a host or the standalone, since the tests only cover the processing and the meters.

## Where things are

- `src/quantize.rs`: the quantizer grid (ADR 0003) and the noise generator for dither and jitter (ADR 0006).
- `src/filter.rs`: the four-pole SVF low pass that follows the reduced rate (ADR 0005), the optional eight-pole one ahead of it (ADR 0021), and the DC blocker.
- `src/crusher.rs`: `Crusher`, the whole chain in order: drive, anti-alias filter, sample-and-hold (ADR 0004), dither and quantizer, smoothing filter, DC blocker, mix, output. Also the fades (ADR 0007).
- `src/lib.rs`: the parameters, their smoothers, and the scope ring and meters shared with the editor (ADR 0008).
- `src/presets.rs`: the factory presets, applied by the editor through the host (ADR 0013).
- `src/user_presets.rs`: the user presets as JSON files in the Documents folder, copied unchanged from Open Lo-fi (ADR 0015, which follows Open Lo-fi's ADR 0016).
- `src/editor.rs`: the waveform, the meters, the knobs and switches, the preset menu and the Updates menu.
- `src/update_check.rs`: the opt-in update notice (ADR 0017), copied from Open Bass Pedalboard with this repository's URLs.
- `src/accessibility.rs`: the knobs' arrow keys and the contrast and colour-vision checks (ADR 0020).
- `src/host_tests.rs`: block-size, sample-rate, latency and session checks (ADR 0018). Test-only.
- `au/`: the AUv2 (`build.sh`, ADR 0012) and the AUv3 (`build-auv3.sh`, needs Xcode, ADR 0019).
- `installer/`: the Windows wizard (`windows/`, ADR 0011), the macOS package (`macos/`, ADR 0014) and the Linux packages (`linux/build.sh`: .deb, .rpm and Arch, system-wide, ADR 0016).

## Rules the code depends on

- **`2^n` levels at `n` bits:** the quantizer's grid is fixed by ADR 0003, and `whole_bit_depths_give_exactly_two_to_the_n_levels` checks it.
- **Nothing clicks:** knobs are smoothed in `lib.rs`, whole bit-depth changes crossfade, and switches fade in `Crusher` (ADR 0007). A new switch fades like the others and joins `switches_fade`.
- **No mix is dry, bit for bit:** `no_mix_is_bit_exact_dry` must keep passing; don't put a stage on the dry path.
- **No latency:** the plugin reports none. If one is ever added, report it from `activate()` only, never from a parameter (ADR 0018, CLAP 1.2).
- **Real-time safe `process`:** nothing allocates after `activate`, and nothing locks. `assert_process_allocs` fails debug builds that allocate in `process`, so test with a debug build after touching that path.
- **Saved identities are permanent:** hosts save the parameter `#[id]`s, the `QuantizeMode`, `RateMode` and `Dither` variants, `CLAP_ID`, `VST3_CLASS_ID`, the AU's manufacturer and subtype codes (`Hmlt`, `Bcrs`) in `au/CMakeLists.txt` (ADR 0012), the AUv3's subtype `Bcr3` and bundle identifiers (ADR 0019), the installer's `AppId` (ADR 0011), the macOS package identifiers (ADR 0014) and the Linux package names (ADR 0016). Renaming one breaks every saved session or install, so add new ones beside the old ones. Parameter ranges are saved too.
- **User preset files:** the `user-preset` persist key, and the JSON format of `src/user_presets.rs` (`format`, `plugin`, parameter IDs in `values`), are saved identities (ADR 0015). Keep `src/user_presets.rs` identical to the copy in the other Hamelatoire plugins, so fixes go to each.
- **GPL-3.0-or-later:** the project's licence (ADR 0002). A new dependency needs a GPL-compatible licence.

## Pull requests

- `main` only accepts pull requests, and a ruleset requires the checks `Build windows`, `Build linux` and `Build macos-universal` by name. Renaming the build job in `.github/workflows/build.yml` means updating the ruleset.
- A merged pull request publishes a release only when it has a `release:patch`, `release:minor` or `release:major` label (ADR 0010). Leave the label to the user unless they name one.
- Commit with the GitHub noreply address. The repository is public, so personal email addresses, local paths and credentials stay out of commits.
- Stage files by exact path.
- Show visible changes with screenshots in the pull request description. For changes with nothing visible, say so instead.
- After a release, `/update-website` brings `site/` up to date with it.
