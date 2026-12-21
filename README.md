# PipeWire Effects

A desktop app for adding equalizers, impulse responses (convolution) and
LADSPA/LV2 plugins to PipeWire devices.

It is written in Rust, with a Qt Quick (QML) interface built on
[CXX-Qt](https://github.com/KDAB/cxx-qt). On KDE Plasma the controls use
the Breeze desktop style and your color scheme.

## What it does

You create **effect chains**:

- **Output chain**: a new virtual speaker. Audio you play to it goes through the
  effects and then to the real output device you choose (or the default one).
- **Input chain**: a new virtual microphone. It records from a real input
  through the effects.

Each chain holds any number of effects, applied from top to bottom:

| Effect | What it does |
| --- | --- |
| Equalizer | Parametric EQ (peaking, shelves, low/high pass, notch, band pass, all pass) with a live response graph. Imports and exports EqualizerAPO / AutoEq `ParametricEQ.txt` files. Has a 10-band graphic preset. |
| Impulse response | Convolution with a WAV/FLAC/… file: room or headphone correction, reverb, HRTF. Stereo files give each channel its own response. |
| Gain | Flat gain in dB. |
| Delay | Delay in ms, e.g. for lip-sync. |
| LADSPA plugin | Any installed LADSPA plugin. The browser reads the plugin's ports, control ranges and defaults directly. |
| LV2 plugin | Any LV2 plugin. The browser uses `lv2ls`/`lv2info` (lilv utilities); you can also enter the URI and ports by hand. |

Untick an effect to bypass it. Use the arrows to reorder.

## How it works

Every chain is a PipeWire `libpipewire-module-filter-chain` graph:

- The app's settings: `~/.config/pwfx/pwfx.json`
- Generated PipeWire config per chain: `~/.config/pwfx/chains/<id>.conf`
- A systemd user unit template: `~/.config/systemd/user/pwfx@.service`

Ticking **Active** enables and starts `pwfx@<id>.service`. It runs
`pipewire -c <chain>.conf` next to your main PipeWire daemon and starts with
PipeWire every time you log in. **Apply** restarts just that chain, so
the rest of your audio is never interrupted. **Apply automatically** does
this shortly after every edit, which is handy while tuning an EQ.

**More → Show Generated Configuration** shows the exact config. **More → Save
as Drop-in** exports it for `~/.config/pipewire/pipewire.conf.d/` if you would
rather load it inside the main daemon. Don't also keep the chain active in that case.

**Make Default** makes the running chain the default output or input device
(through `wpctl`, or `pactl` as a fallback).

## Flatpak

This is the easiest way to install on Fedora Kinoite, Silverblue and other
atomic systems, and works on any distribution. You need Flathub:

```bash
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
```

Install the builder:

```bash
flatpak install --user flathub org.flatpak.Builder
```

Then build and install from the repository folder:

```bash
git clone https://github.com/HarleyGaniere/pipewire-effects.git
```

```bash
cd pipewire-effects
```

```bash
flatpak run org.flatpak.Builder --user --install --install-deps-from=flathub --force-clean build-dir flatpak/io.github.HarleyGaniere.PipeWireEffects.yml
```

Run it from the menu (**PipeWire Effects**) or with:

```bash
flatpak run io.github.HarleyGaniere.PipeWireEffects
```

Every push also builds a bundle on GitHub Actions (**Actions → Flatpak →
Artifacts**). Install a downloaded bundle with:

```bash
flatpak install --user pipewire-effects.flatpak
```

About the sandbox: the chains run as PipeWire processes on the host, under
systemd user services. The app therefore uses `flatpak-spawn --host` to run
`pw-dump`, `wpctl`, `systemctl --user`, `journalctl` and the lilv tools. That
permission (`org.freedesktop.Flatpak`) means the sandbox does not really
confine the app. The app also reads your home folder (for impulse response
files) and the system's `/usr` (for LADSPA plugins), and writes only
`~/.config/pwfx` and `~/.config/systemd/user`. Configs are shared with a
non-Flatpak install. A LADSPA plugin that needs libraries the KDE runtime
lacks won't show in the plugin browser. You can still add it by typing its
path, label and port names.

After changing dependencies in `Cargo.lock`, regenerate the offline crate list:

```bash
python3 flatpak/cargo-sources.py
```

## Building

You need Rust (stable), Qt 6 with Qt Quick, and a C++ compiler. The compiler
is needed because Qt itself is C++ and CXX-Qt generates binding code at build
time; there is no C or C++ source in this project.

On Fedora Kinoite or Silverblue, build inside a toolbox (`toolbox create`,
then `toolbox enter`) with the Fedora packages below, then run the binary on
the host. Or use the Flatpak above.

Arch:

```bash
sudo pacman -S rust qt6-base qt6-declarative
```

Fedora:

```bash
sudo dnf install cargo gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel
```

Debian / Ubuntu / KDE neon:

```bash
sudo apt install cargo g++ qt6-base-dev qt6-declarative-dev qml6-module-qtquick-controls qml6-module-qtquick-dialogs qml6-module-qtquick-layouts qml6-module-qtquick-templates qml6-module-qtquick-window qml6-module-qtqml-workerscript
```

Build:

```bash
cargo build --release
```

If the build finds Qt 5 instead of Qt 6, point it at Qt 6's qmake:

```bash
QMAKE=qmake6 cargo build --release
```

Run it:

```bash
./target/release/pwfx
```

Install it for your user, with a menu entry:

```bash
cargo install --path .
```

```bash
install -Dm644 data/io.github.HarleyGaniere.PipeWireEffects.desktop ~/.local/share/applications/io.github.HarleyGaniere.PipeWireEffects.desktop
```

```bash
install -Dm644 data/io.github.HarleyGaniere.PipeWireEffects.svg ~/.local/share/icons/hicolor/scalable/apps/io.github.HarleyGaniere.PipeWireEffects.svg
```

`cargo install` puts `pwfx` in `~/.cargo/bin`, which must be on your `PATH`
for the menu entry to work.

Run the tests:

```bash
cargo test
```

### Runtime requirements

- PipeWire ≥ 0.3.60 with the filter-chain module, and a systemd user session
- On Plasma the Breeze look comes from `qqc2-desktop-style`, which Plasma
  already installs. Elsewhere the app falls back to Qt's Fusion style.
- Optional: LADSPA plugins (e.g. `swh-plugins`, `calf`, `bs2b-ladspa`); LV2
  plugins plus the lilv utilities (`lilv-utils` / `lilv`) for the LV2 browser

## Troubleshooting

- **Chain shows "Failed"**: open **More → Show Service Log**. A missing IR file
  or a wrong plugin port name is the usual cause.
- **Watch every chain's service**:

  ```bash
  journalctl --user -u 'pwfx@*' -f
  ```

- **Remove everything**: delete each chain in the app (this stops and disables its
  service), then remove `~/.config/pwfx` and `~/.config/systemd/user/pwfx@.service`.

## Code layout

| Path | Contents |
| --- | --- |
| `src/model.rs` | Chains and effects, stored as JSON |
| `src/confgen.rs` | Builds the filter-chain graph and PipeWire config |
| `src/pipewire.rs` | Device list (`pw-dump`), default device, systemd service control |
| `src/plugins.rs` | LADSPA scanning (loads plugin libraries directly), LV2 via lilv tools, audio file channel detection |
| `src/eq.rs` | EQ frequency response and EqualizerAPO / AutoEq import/export |
| `src/host.rs` | Running host programs and mapping host paths, also from inside Flatpak |
| `src/bridge.rs` | The `Backend` object the QML interface talks to |
| `qml/` | The interface |
| `data/` | Desktop entry, icon, AppStream metainfo |
| `flatpak/` | Flatpak manifest and offline crate list |

## Notes

- The response graph is computed at 48 kHz using standard biquad formulas.
- The preamp and Gain effects use a 0 Hz high shelf. This is the usual way to
  get a flat gain from the builtin filter-chain filters, and works on all
  PipeWire versions.
- A plugin with N audio inputs/outputs is instanced once per group of N
  channels. For example, a stereo compressor on a 5.1 chain gets 3 instances.
