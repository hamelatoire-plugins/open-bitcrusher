# Open Bitcrusher

A bitcrusher and sample-rate reducer, in VST3 and CLAP formats (plus Audio Unit on macOS),
written in Rust with [nice-plug](https://codeberg.org/RustAudio/nice-plug) and egui. Lower the
bit depth for grit, hold samples for that aliased lo-fi crunch, or tame both with filters and
dither, and watch the stepped result against the input.

<img src="docs/screenshots/plugin.png" alt="The bitcrusher's waveform, with a sine in blue and its 3-bit, 24x downsampled steps in orange over the quantizer's levels, the input and output meters, and the knobs and switches" width="720">

- **Bit depth** from 1 to 24 bits, with exactly `2^n` levels at `n` bits. In the
  **Fractional** mode the bit depth sweeps smoothly between whole bits.
- **Quantizer:** **mid-tread** (a level at zero, like an integer converter; silence stays
  silent) or **mid-rise** (levels symmetric around zero).
- **Sample-rate reduction** by sample-and-hold, as a **downsample factor** (1× to 64×) or a
  **target rate in Hz** (50 Hz to 48 kHz) that sounds the same at any host rate.
- **Jitter** varies each hold's length at random, like a wobbly converter clock.
- **Anti-alias** filter before the hold and **smoothing** filter after it, both 24 dB per
  octave just under the reduced rate's Nyquist frequency: turn them off to keep the aliasing.
- **Dither:** off or TPDF of one step. There's no noise shaping.
- **Drive** before the crusher (-12 to +24 dB, clipping at full scale), **mix** and **output**.
- **DC blocker** on the crushed signal, on by default.
- **Factory presets:** twelve starting points from Light Grit and Vintage Sampler through
  Telephone Line, Alias Shimmer and One-Bit Fuzz to Total Wreck. The menu in the header applies
  one as an undoable change and shows its name until a knob moves; mix and output stay where
  you put them.
- **User presets:** save the current settings under a name, load them from the same menu and
  delete them. Each is a JSON file in `Documents/Hamelatoire/Open Bitcrusher/Presets` (or
  `Library/Audio/Presets/Hamelatoire/Open Bitcrusher/Presets` on macOS); the menu's Folder button
  opens it.
- A scrolling **waveform** of the input against the crushed signal, with the quantizer's levels
  behind it at low bit depths, four zooms, zero-crossing sync and freeze, plus **input and
  output peak meters**.
- Every knob is smoothed, a change of bit depth crossfades and every switch fades, so automating
  any of them doesn't click. At 0 % mix the output is the dry input, bit for bit.
- **Simple and advanced views:** SIMPLE (the default) shows drive, bits, rate, mix and output;
  ADVANCED adds jitter, the quantizer, fractional bits, rate mode, dither and the filters.
  Hidden controls keep working, and the simple view names any that are away from their
  defaults. The preset menu is in both.

<img src="docs/screenshots/simple.png" alt="The simple view: the waveform, the meters and five knobs" width="360"> <img src="docs/screenshots/advanced.png" alt="The advanced view, with jitter, the quantizer, dither and filter controls" width="360">

- Stereo or mono. Drag the corner to resize the window. Drag a knob up or down to turn it, hold
  Shift for fine steps, and double-click to reset it.

## How it works

`src/crusher.rs` runs on the audio thread. `Crusher` takes each sample through the drive, the
anti-alias filter, the sample-and-hold (a countdown in host samples, ADR 0004), the dither and
the quantizer (`src/quantize.rs`, ADR 0003 and 0006), the smoothing filter (`src/filter.rs`,
ADR 0005), the DC blocker, the mix and the output gain. `src/lib.rs` holds the parameters and
their smoothers, and while the window is open feeds the meters and a ring of recent samples to
`src/editor.rs`, which draws the waveform (ADR 0008). Nothing is allocated on the audio thread.

Decisions behind the design, and the alternatives that were turned down, are recorded in
[`docs/adr/`](docs/adr). Check there before changing how something works. An ADR marked
`proposed` isn't built on `main` yet.

## Building

```sh
cargo xtask bundle open_bitcrusher --release
```

This writes `target/bundled/OpenBitcrusher.vst3` and `OpenBitcrusher.clap`. On Windows, copy
them to `C:\Program Files\Common Files\VST3` and `C:\Program Files\Common Files\CLAP`, or use the
installer below.

Every push to `main` and every pull request is built for Windows, Linux and macOS (universal:
Apple Silicon and Intel) by `.github/workflows/build.yml`. The bundles are attached to each run
as artifacts. A pull request that only changes the website or documentation (`site/`, `docs/`,
`.claude/`, `.github/workflows/pages.yml` or any `.md` file) skips the build steps, so its
required checks pass at once.

The macOS build also has `OpenBitcrusher.component`, an Audio Unit for Logic, GarageBand and
other hosts that only load Audio Units. It's the CLAP wrapped with
[clap-wrapper](https://github.com/free-audio/clap-wrapper), with the CLAP inside it, so it works
on its own. To build it on a Mac, run `./au/build.sh` after
`cargo xtask bundle-universal open_bitcrusher --release`. CI checks it with Apple's `auval`.

It also has `OpenBitcrusher AUv3.app`, which carries the same plugin as an Audio Unit v3
extension for hosts that load only AUv3. Copy it to `/Applications` and open it once so macOS
lists the extension. Build it with `./au/build-auv3.sh` (needs Xcode) after the same bundle step
([ADR 0019](docs/adr/0019-auv3-through-clap-wrapper.md)).

The editor's **Updates** menu can tell you when a newer release is out. It's off until you tick
**Check for updates**; then it asks GitHub at most once a day, sending only your IP address and
the plugin's version, and never downloads anything
([ADR 0017](docs/adr/0017-opt-in-update-notice.md)).

The macOS builds aren't signed, so macOS blocks them at first. After copying them to
`~/Library/Audio/Plug-Ins/VST3`, `~/Library/Audio/Plug-Ins/CLAP` and
`~/Library/Audio/Plug-Ins/Components`, clear the quarantine flag with
`xattr -dr com.apple.quarantine` on each bundle.

There's also a standalone app:

```sh
cargo run --release --bin bitcrusher-standalone -- --input-device ""
```

An empty `--input-device` lists the available inputs. Pass one of the names to process it. If
WASAPI complains about the buffer size, pass `--sample-rate` and `--period-size` to match the
interface, such as `--sample-rate 44100 --period-size 1024`.

### Installing on Windows with the wizard

Download `open-bitcrusher-<version>-windows-setup.exe` from the
[latest release](https://github.com/hamelatoire-plugins/open-bitcrusher/releases/latest) and run
it. It asks for administrator rights, then has a checkbox for each format: VST3 goes to
`C:\Program Files\Common Files\VST3` and CLAP to `C:\Program Files\Common Files\CLAP`. Run it
again to update. The installer isn't signed, so SmartScreen may warn about it. Choose
"More info", then "Run anyway".

To build the installer yourself, install [Inno Setup](https://jrsoftware.org/isinfo.php) 6,
bundle the plugin, then run `installer/windows/build.ps1`:

```powershell
cargo xtask bundle open_bitcrusher --release
./installer/windows/build.ps1
```

It writes the installer to `target/installer/`.

### Installing on macOS with the installer

Download `open-bitcrusher-<version>-macos.pkg` from the
[latest release](https://github.com/hamelatoire-plugins/open-bitcrusher/releases/latest) and open it.
Choose **Customize** to untick formats. The plugin (universal: Apple Silicon and Intel) goes to
`/Library/Audio/Plug-Ins/VST3`, `.../CLAP` and `.../Components` (the Audio Unit),
so the installer asks for an administrator password. Open a newer one to update.

The package isn't signed or notarized yet, so macOS refuses to open it at first:

- **macOS 15 Sequoia and later:** click **Done**, open **System Settings → Privacy & Security**,
  scroll down to the message about the package and click **Open Anyway**, then confirm with your
  password.
- **macOS 14 and earlier:** Control-click (or right-click) the package in Finder, choose
  **Open**, then **Open** again in the dialog.

Plugins installed by the package aren't quarantined, so they load without the `xattr` step the
zip needs. If you copied the plugin to `~/Library/Audio/Plug-Ins` before, delete that copy so
your host doesn't list it twice. macOS has no uninstaller for packages: to remove the plugin,
delete its bundles from the folders above, then forget its receipts:

```sh
pkgutil --pkgs | grep com.hamelatoire.open-bitcrusher
sudo pkgutil --forget com.hamelatoire.open-bitcrusher.vst3   # and .clap, .au
```

To build the package yourself on a Mac, bundle the plugin and the Audio Unit as above, then run
`./installer/macos/build.sh`. It writes the package to `target/installer/`. See
[ADR 0014](docs/adr/0014-macos-installer-with-pkgbuild.md).

### Installing on Linux with a package

Each release has a package for each distribution family, from the
[latest release](https://github.com/hamelatoire-plugins/open-bitcrusher/releases/latest):

- Debian and Ubuntu: `open-bitcrusher-<version>-linux-amd64.deb`, with `sudo apt install ./<file>`
- Fedora: `open-bitcrusher-<version>-linux-x86_64.rpm`, with `sudo dnf install ./<file>`
- Arch: `open-bitcrusher-<version>-linux-x86_64.pkg.tar.zst`, with `sudo pacman -U ./<file>`

The plugins go to `/usr/lib/vst3/OpenBitcrusher.vst3` and `/usr/lib/clap/OpenBitcrusher.clap`,
where hosts look by default. Installing needs root. Remove the plugin with the same package
manager: `sudo apt remove open-bitcrusher`, `sudo dnf remove open-bitcrusher` or
`sudo pacman -R open-bitcrusher`.

Without root, copy the bundles into `~/.vst3` and `~/.clap` from the zip instead. Then your host
may list the plugin twice if the package is installed too.

To build the packages yourself, bundle the plugin, then run `./installer/linux/build.sh`. It
builds whichever of `dpkg-deb`, `rpmbuild` and `makepkg` is installed, and writes to
`target/installer/`. Run `makepkg` as a normal user. See
[ADR 0016](docs/adr/0016-linux-packages.md).

## Tests

```sh
cargo test --lib
```

The tests check that the output takes exactly `2^n` levels at `n` bits in both quantizer modes,
that the levels stay inside full scale and a fractional bit depth falls between whole ones, that
the sample-and-hold holds for the right number of samples by factor and in hertz at host rates
from 44.1 to 192 kHz, and that jitter keeps the average rate. They check that TPDF dither is
zero-mean and lets a constant between two levels average back to itself, that the anti-alias
filter removes aliasing, that the filters are Butterworth and the DC blocker removes offsets,
that bit-depth changes crossfade and switches fade without jumps, and that 0 % mix gives the dry
input bit for bit. They also check that every preset names real parameters with in-range values, sets
them when applied, is recognised until a knob moves, and makes sound without NaNs. The user preset module checks that presets save, load and delete as JSON, that unknown and missing parameters are handled, and that bad files are skipped.

## Releases

To publish a [release](https://github.com/hamelatoire-plugins/open-bitcrusher/releases), add a
label to the pull request before merging it:

| Label           | Example         |
| --------------- | --------------- |
| `release:patch` | 0.1.4 → 0.1.5   |
| `release:minor` | 0.1.4 → 0.2.0   |
| `release:major` | 0.1.4 → 1.0.0   |

A merge without one of these labels publishes nothing. The release has the VST3 and CLAP
bundles for Windows, Linux and macOS attached, the Audio Unit in the macOS zip, and the Windows and macOS
installers, and the Linux packages (.deb, .rpm and Arch). To publish a specific version, push a tag
such as `v0.2.0`. See [ADR 0010](docs/adr/0010-release-label-on-the-pull-request.md).

After a release, run `/update-website` in Claude Code. The skill in
`.claude/skills/update-website/` compares the site in `site/` with what the release contains,
then opens a pull request for whatever is out of date.

## Licence

GPL-3.0-or-later; see `COPYING`.
