<p align="center">
  <img src="assets/screen-manager.svg" alt="ScreenManager icon" width="112">
</p>

<h1 align="center">ScreenManager</h1>

<p align="center">
  <b>A lightweight visual display manager for Hyprland and Niri.</b><br>
  See your displays to scale, drag them into place, and change resolution, refresh rate and scale without editing a file.
</p>

<p align="center">
  <a href="https://github.com/HubDevCode/ScreenManager/releases/latest"><img src="https://img.shields.io/github/v/release/HubDevCode/ScreenManager?color=26a69a" alt="Latest release"></a>
  <a href="https://github.com/HubDevCode/ScreenManager/actions/workflows/release.yml"><img src="https://github.com/HubDevCode/ScreenManager/actions/workflows/release.yml/badge.svg" alt="Release build"></a>
  <img src="https://img.shields.io/badge/platform-Linux%20%C2%B7%20Wayland-informational" alt="Linux, Wayland">
  <img src="https://img.shields.io/badge/compositor-Hyprland%20%7C%20Niri-58e1ff" alt="Hyprland and Niri">
  <img src="https://img.shields.io/badge/language-Rust-dea584" alt="Rust">
</p>

![ScreenManager with three displays, one of them selected](docs/screenshot.png)

## Contents

- [Features](#features)
- [Compatibility](#compatibility)
- [Install](#install)
- [Using the app](#using-the-app)
- [Making changes permanent](#making-changes-permanent)
- [Build from source](#build-from-source)
- [How it works](#how-it-works)
- [Project structure](#project-structure)
- [Development](#development)
- [Troubleshooting](#troubleshooting)
- [Limitations](#limitations)
- [License](#license)

## Features

**Arrange**

- Displays are drawn to scale, taking resolution, scale and rotation into account.
- Drag a display to move it. The new position is applied when you release it.
- Edges snap together, so displays line up without gaps.
- Displays cannot overlap: one dropped on top of another goes to the nearest free position.
- The other displays stay where they are, even those the compositor had placed automatically.

**Configure**

- Resolution and refresh rate, chosen from the modes the display reports.
- Exact X/Y position, including negative coordinates.
- Scale from 0.5× to 4×. Displays to the right and below move to stay attached when the size changes.
- On Hyprland, rotation, VRR, 10-bit color, color preset and mirroring are preserved.

**Keep track**

- The compositor is detected automatically.
- The list refreshes every two seconds, so displays you plug in or unplug appear and disappear on their own.
- Edits you have not applied yet survive a refresh.
- Displays that are turned off are listed too.
- You are told when the compositor rejects a change or corrects a value.
- The interface is available in Italian and English.

## Compatibility

| Compositor | Commands used | Status |
|---|---|---|
| Hyprland, Lua configuration | `hyprctl monitors all -j`, `hyprctl eval` | Tested on 0.57.2 |
| Hyprland, older releases with `hyprland.conf` | `hyprctl monitors all -j`, `hyprctl keyword monitor` | Used automatically when `eval` is unavailable; not tested on a real old release |
| Niri | `niri msg --json outputs`, `niri msg output` | Tested on 26.04 |

Other compositors, such as Sway, GNOME and KDE Plasma, are not supported.

## Install

### AppImage

Download the AppImage from the [latest release](https://github.com/HubDevCode/ScreenManager/releases/latest), make it executable and run it:

```sh
chmod +x ScreenManager-*-x86_64.AppImage
./ScreenManager-*-x86_64.AppImage
```

It needs:

- a 64-bit x86 system with glibc 2.35 or newer;
- a running Hyprland or Niri session, with `hyprctl` or `niri` in the `PATH`;
- FUSE, which most distributions install by default. Without it, add `--appimage-extract-and-run` to the command.

The graphics and Wayland libraries come from your system, which already has them for the compositor.

To check the download, put `SHA256SUMS` from the same release next to it and run:

```sh
sha256sum -c SHA256SUMS
```

### From source

See [Build from source](#build-from-source).

## Using the app

1. Start ScreenManager inside your Hyprland or Niri session.
2. Select a display, from the list on the left or in the layout.
3. **Drag** it to move it. This is applied as soon as you release it.
4. Or use the panel on the right to set **resolution**, **position** and **scale**, then press **Apply changes**.

| Control | What it does |
|---|---|
| **Refresh** / **Scansiona** | Reads the displays again at once, without waiting for the automatic refresh |
| **English** / **Italiano** | Switches the language. The app starts in Italian |
| Number fields | Drag sideways to change the value, or click to type it |

Messages appear under the button: green for a result, red for an error.

## Making changes permanent

ScreenManager changes the **running session only** and never edits your configuration files. Changes are lost when the compositor restarts, and may be lost when its configuration is reloaded. To keep an arrangement, copy its values into your configuration.

**Hyprland, Lua** (`~/.config/hypr/hyprland.lua`)

```lua
hl.monitor({ output = "eDP-1", mode = "2560x1600@165", position = "0x0", scale = 1.25 })
hl.monitor({ output = "DP-1", mode = "3840x2160@60", position = "2048x0", scale = 1.5 })
```

**Hyprland, older releases** (`~/.config/hypr/hyprland.conf`)

```ini
monitor = eDP-1, 2560x1600@165, 0x0, 1.25
monitor = DP-1, 3840x2160@60, 2048x0, 1.5
```

**Niri** (`~/.config/niri/config.kdl`)

```kdl
output "eDP-1" {
    mode "2560x1600@165.000"
    scale 1.25
    position x=0 y=0
}

output "DP-1" {
    mode "3840x2160@60.000"
    scale 1.5
    position x=2048 y=0
}
```

Positions are in logical pixels, that is, after scaling: a 2560-pixel-wide display at 1.25× takes up 2048, so the next one starts at `x = 2048`. On Niri the refresh rate must match a listed mode exactly; `niri msg outputs` prints them.

## Build from source

You need [Rust](https://rustup.rs) 1.88 or newer and a C linker, such as the one in `gcc`.

```sh
git clone https://github.com/HubDevCode/ScreenManager.git
cd ScreenManager
cargo build --release
./target/release/screen-manager
```

To install it for your user, with an entry in the application launcher:

```sh
install -Dm755 target/release/screen-manager ~/.local/bin/screen-manager
install -Dm644 assets/screen-manager.desktop ~/.local/share/applications/screen-manager.desktop
install -Dm644 assets/screen-manager.svg ~/.local/share/icons/hicolor/scalable/apps/screen-manager.svg
```

`~/.local/bin` must be in the `PATH` of your session.

### Build the AppImage

```sh
packaging/appimage/build.sh
```

The result is in `build/appimage/`. The script also needs `curl`: it downloads fixed versions of the AppImage tools and verifies their checksums. The AppImage requires a glibc at least as recent as the one on the machine that built it.

## How it works

ScreenManager has no daemon and talks to the compositor only through its command-line tool.

1. **Detect.** `HYPRLAND_INSTANCE_SIGNATURE` and `NIRI_SOCKET` show which compositors may be running. If both are set, `XDG_CURRENT_DESKTOP` decides which to try first, and the one that answers is used.
2. **Read.** The JSON list of outputs is turned into one common model for both compositors.
3. **Plan.** The requested change is snapped and kept clear of other displays, and the position of every other display is pinned. Otherwise, displays placed automatically would move around the pinned one.
4. **Apply.** Hyprland receives complete rules, because a partial rule would reset whatever it leaves out on a display that has no rule of its own. Niri receives only the mode and scale that changed, followed by the positions.
5. **Verify.** The outputs are read again and compared with the request, because compositors can correct or ignore a value without reporting an error.

## Project structure

```text
src/main.rs                     Window, interaction and drawing
src/backend.rs                  Detection, parsing, layout planning and commands
assets/                         Icon and desktop entry
docs/                           Images for this page
packaging/appimage/build.sh     Builds the AppImage
packaging/release-notes/        Description of each release
.github/workflows/release.yml   Tests, builds and publishes a release
```

The interface uses [egui](https://github.com/emilk/egui) through `eframe`.

## Development

```sh
cargo test
cargo clippy --all-targets
cargo fmt --check
```

One more test changes real outputs, so it is skipped by default. **Run it only inside a nested, disposable compositor**, because it moves and rescales a display:

```sh
cargo test -- --ignored live
```

### Publish a release

1. Update `version` in `Cargo.toml` and run `cargo build` to update `Cargo.lock`.
2. Describe the release in `packaging/release-notes/v<version>.md`.
3. Commit, then push a matching tag:

```sh
git tag v0.1.0
git push origin v0.1.0
```

GitHub Actions runs the tests, builds the AppImage and publishes it with its checksum.

## Troubleshooting

| Problem | What to do |
|---|---|
| **No compositor detected** | Start the app from inside the Hyprland or Niri session, so that it receives the session's environment variables. |
| **`hyprctl` or `niri`: no such file** | Make sure the command is installed and in the `PATH` of the session. |
| **"The compositor adjusted some values"** | The scale or mode is not valid for that display, and the compositor used the closest one. Hyprland, for example, needs a scale that gives a whole number of logical pixels. |
| **Changes disappear** | They apply to the running session only. See [Making changes permanent](#making-changes-permanent). |
| **The AppImage does not start because of FUSE** | Run it with `--appimage-extract-and-run`, or install your distribution's `fuse3` package. |
| **The AppImage asks for a newer `GLIBC`** | Your system is older than glibc 2.35. Build from source instead. |

If something else goes wrong, [open an issue](https://github.com/HubDevCode/ScreenManager/issues) with the compositor's version and the output of `hyprctl monitors all -j` or `niri msg --json outputs`. Remove serial numbers first if you would rather not share them.

## Limitations

- Changes are not saved to the compositor's configuration.
- There is no confirmation countdown: if a mode leaves a display black, restore it from another display or reload the compositor's configuration.
- Displays cannot be turned on or off, rotated or mirrored from the app.
- The panels overlap in a very narrow window.
- The AppImage is built for x86_64 only.

## License

No license has been chosen yet, so the default copyright rules apply.
