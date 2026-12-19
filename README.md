# ScreenManager

ScreenManager is a lightweight desktop display manager for **Hyprland** and **Niri**. It provides a visual overview of connected displays, lets you arrange them by dragging, and exposes common output settings in one place.

The interface supports **Italian and English**. Use the language button in the top bar to switch languages.

## Features

- Detects whether the current session is running Hyprland or Niri.
- Lists connected displays and shows their resolution and refresh rate.
- Refreshes the display list every two seconds, so hot-plugging a monitor updates the view automatically.
- Shows a visual desktop layout, drawn to scale. Drag a display to change its position; the new position is applied when you release it. Displays snap to each other's edges and cannot overlap.
- Keeps the other displays in place, including those positioned automatically, and preserves rotation, VRR, 10-bit color and mirroring on Hyprland.
- Selects a display to edit its resolution, position, and scale in the settings panel.
- Uses the compositor's command-line IPC tools to read and apply settings.

## Requirements

- A Linux desktop session running Hyprland or Niri.
- Rust and Cargo (stable toolchain).
- `hyprctl` in the `PATH` when using Hyprland. Both the Lua configuration (`hyprctl eval`) and the older `hyprland.conf` (`hyprctl keyword`) are supported.
- `niri` in the `PATH` and `NIRI_SOCKET` set by the session when using Niri.
- Native graphics dependencies required by `eframe` on your distribution. Wayland support is enabled; X11 support is also compiled in.

## Build and run

From the project directory, inside the compositor session:

```sh
cargo run --release
```

To build without launching the window:

```sh
cargo build --release
```

The executable is written to `target/release/screen-manager`.

## Using the app

1. Launch ScreenManager from the Hyprland or Niri session.
2. Select a display from the left panel or click its rectangle in the layout.
3. Drag the rectangle to arrange displays relative to one another. The change is applied on release.
4. Use the right panel to set resolution, X/Y position, or scale, then choose **Apply changes**.
5. Use **Refresh** to rescan immediately. Otherwise, connection changes are detected automatically within about two seconds.

Settings are applied to the running compositor session only. To survive a restart or a configuration reload, save them in the compositor's own configuration: `hl.monitor` rules on Hyprland, `output` blocks in `config.kdl` on Niri.

## Project structure

```text
Cargo.toml       Rust package definition and dependencies
Cargo.lock       Locked dependency versions
src/main.rs      Application window and interaction
src/backend.rs   Compositor detection, display parsing, layout planning and commands
```

## Tests

```sh
cargo test
```

`cargo test -- --ignored live` also moves and rescales real outputs. Run it only inside a nested, disposable compositor.

## Troubleshooting

- **No compositor detected:** launch the app from inside a Hyprland or Niri session so the session environment variables are available.
- **Command not found:** ensure `hyprctl` or `niri` is installed and available in `PATH`.
- **Niri connection error:** launch from the Niri session so `NIRI_SOCKET` is set.
- **Changes do not persist:** live changes apply to the current session only; save them in the compositor's configuration.
- **"The compositor adjusted some values":** the requested scale or mode is not valid for that display, so the compositor used the closest one.

## License

No license has been selected yet.
