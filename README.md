<p align="center">
  <img src="assets/io.github.lucas_martinati.G502Hub.svg" alt="G502 Hub logo" width="112" height="112" />
</p>

<h1 align="center">G502 Hub</h1>

<p align="center">
  Native Rust daemon &amp; GTK4 / libadwaita studio for the wired <strong>Logitech G502 HERO</strong> (<code>046d:c08b</code>) on Linux.
</p>

Derived from [Ahmedxsaad/g502-hub](https://github.com/Ahmedxsaad/g502-hub) (GPL-3.0-or-later).  
This fork is developed independently as a 100% native Rust implementation (no Python or Qt runtime). The original Python implementation remains preserved in Git history.

---

## Install & updates

Install the latest precompiled release (no root or Rust toolchain required):

```sh
curl -fsSL https://raw.githubusercontent.com/lucas-martinati/g502-hub/rust-main/install.sh | sh
```

Alternatively, download the `.deb` package (`g502-hub_<version>_amd64.deb`) from [GitHub Releases](https://github.com/lucas-martinati/g502-hub/releases/latest) on Debian / Ubuntu:

```sh
sudo apt install ./g502-hub_*_amd64.deb
```

Installed copies automatically check GitHub Releases in the background (with SHA-256 verification and live service handoff, configurable under **Preferences → General → Updates**). You can also check or update manually from the UI or terminal:

```sh
g502-hub --check-update
g502-hub --update
```

## Features

- **Native GTK4 + libadwaita + PangoCairo UI**: G HUB-inspired dark interface with interactive contour-fitted G502 HERO diagram, live LED zone preview, and drag-and-drop binding & macro assignment.
- **Buttons, G-Shift, F13–F24 & Toggle**: Primary and G-Shift layers for all 11 G502 inputs (mouse actions, scroll/tilt, DPI/profile commands, keyboard shortcut recorder, extended `F13`–`F24` function keys, full media controls, macros, and key/click **Hold as Toggle** mode).
- **Sensitivity (DPI) & Polling Rate**: Interactive diamond DPI track with throttled live preview, up to 5 customizable stages, Default & Sniper (DPI Shift) markers, and USB polling rate (125–1000 Hz).
- **Lightsync RGB (Onboard & Live)**:
  - *Onboard memory*: Off, Solid, Breathing, Cycle, per-zone (DPI lights & G logo) or synchronized, with HSV color picker & hex presets.
  - *Real-time effects (`g502-hubd`)*: Color Wave, DPI Colors, Screen Sampler (PipeWire / X11) with live region preview, and Audio Visualizer (Pulse / Spectrum / Rainbow).
- **Macro Studio**: Visual step timeline with live keystroke recording, editable keys/modifiers, per-step **Hold duration (`hold_ms`)**, text & emojis (AZERTY/XKB-aware via `libxkbcommon`), uniform standard delays, mouse clicks/scroll/move, media controls, **Once / Held / Toggle / 3-Phase Sequence** (On Press · While Held · On Release) playback over Linux `uinput`, and optional onboard flash storage (with 252-byte parity validation).
- **Onboard Profiles & Backups**: Manage all 5 onboard slots (rename, activate, G9 cycle toggle, copy, factory reset, `.json` import/export) plus automatic factory-profile initialization on new mice, full onboard memory snapshots, and automatic session backups before flash writes.
- **Games & Apps Automation**: Automatic profile & lighting rules with 3-second anti-flicker grace period, triggered by Steam games, active window class/title (X11 & KWin/Wayland), or MPRIS media players (with live album cover art colors & thumbnails), plus CS2 / Dota 2 Game State Integration (GSI) and Logitech LED SDK Bridge for Steam Proton / Wine prefixes.
- **Safe HID++ Flash Engine**: Direct `hidraw` HID++ 2.0 transport with rotating software IDs (stale-reply rejection), CRC verification, 3x retry + automatic sector rollback on failure, read-back verification, and `G502HUB_TRACE=1` packet tracing.
- **Internationalization (i18n)**: Automatic system language detection (`Auto`) + 6 built-in languages (**English, Français, Deutsch, Español, Italiano, Português**) selectable in **Preferences → General**, backed by centralized JSON catalogs in [`locales/`](locales/).

## Build & test from source

### System dependencies (Debian / Ubuntu)

```sh
sudo apt install libgtk-4-dev libadwaita-1-dev libpango1.0-dev libcairo2-dev \
  libxkbcommon-dev libx11-dev libwayland-dev
```

### Build, test, and install

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --release
cargo build --locked --release

# Per-user installation (binaries, desktop launcher, SVG icon, systemd/autostart):
./install.sh

# Or run directly:
./target/release/g502-hub
```

To build only the headless background daemon without GTK4/libadwaita dependencies:

```sh
cargo build --locked --release --no-default-features --bin g502-hubd
```

Useful daemon commands: `g502-hubd --status`, `g502-hubd --stop`.

Closing the graphical window leaves `g502-hubd` running in the background for live effects, macros, and game/app rules. Profile edits are written automatically to the mouse after a short debounce.

## Adding a translation

All UI strings live in [`locales/en.json`](locales/en.json) and [`locales/fr.json`](locales/fr.json). To add a language:

1. Copy `locales/en.json` to `locales/<code>.json` and translate the values.
2. Add the new variant to `Lang` and `LangPref` and register it in `catalog()` inside [`src/bin/gui/i18n.rs`](src/bin/gui/i18n.rs).
3. Run `cargo test --locked` — the `locale_catalogs_have_identical_keys` test automatically verifies key parity across all locales.

## Runtime details & permissions

- **Hardware access (`udev` / `uinput`)**: Writing to the mouse and playing software macros without root requires installing `udev/70-g502-hub.rules` (available one-click under **Preferences → General → Hardware Permissions**).
- **Audio & Screen capture**: Audio visualization uses system `parec` (PipeWire/PulseAudio); screen sampling uses GStreamer (`gst-launch-1.0` with PipeWire desktop portal or `ximagesrc`).
- **Wayland window rules**: Active-window rules on Wayland use the KWin scripting bridge (KDE Plasma).
- **Product photo**: The official Logitech G502 HERO photo is not bundled in the repository (see [`NOTICE.md`](NOTICE.md)); it is downloaded on demand to the local XDG cache via `curl` and can be refreshed in **Preferences**.
- **Desktop integration**: Installs `g502-hub`, `g502-hubd`, `io.github.lucas_martinati.G502Hub.desktop`, and `io.github.lucas_martinati.G502Hub.svg` under `~/.local` without overwriting any upstream Python installation. Config is stored in `~/.config/g502-hub-rust/settings.json`.
