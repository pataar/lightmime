<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/lightmime-logo-dark.svg">
    <img alt="lightmime" src="assets/brand/lightmime-logo.svg" width="440">
  </picture>
</p>

# lightmime

<p>
  <a href="https://lightmime.pataar.nl/docs/"><img src="https://img.shields.io/badge/docs-lightmime.pataar.nl-7C5CFF" alt="Docs"></a>
  <a href="https://github.com/pataar/lightmime/actions/workflows/ci.yml"><img src="https://github.com/pataar/lightmime/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/pataar/lightmime/releases/latest"><img src="https://img.shields.io/github/v/release/pataar/lightmime" alt="Release"></a>
</p>

**Philips Hue screen sync for Linux.** lightmime is a lightweight, native Linux app that syncs your Philips Hue lights
with your screen in real time: a free, open-source alternative to Hue Sync, which Philips only makes for Windows and
macOS.

It watches what is on your screen and colours the lights of a Hue entertainment area to match it: the left of the
picture on the lights to the left of the screen, the top on the lights above it. It streams over the bridge's
Entertainment API, as Hue Sync does, so the lights follow the picture with low latency. Made for Wayland (GNOME, KDE
Plasma, Hyprland, Sway), works on X11. No Hue Sync Box, no Hue account.

**[Website](https://lightmime.pataar.nl/)** · **[Documentation](https://lightmime.pataar.nl/docs/)** ·
**[Install](#install)** · **[FAQ](https://lightmime.pataar.nl/#faq)** ·
**[Troubleshooting](https://lightmime.pataar.nl/docs/troubleshooting.html)**

<img src="docs/src/images/window-light.png#gh-light-mode-only" width="360" alt="The lightmime window while syncing">
<img src="docs/src/images/window-dark.png#gh-dark-mode-only" width="360" alt="The lightmime window while syncing">

- **A small window and a tray icon**: pair with the bridge, pick an area, start syncing and tune brightness, smoothing
  and saturation while it runs. See [Window and tray](https://lightmime.pataar.nl/docs/gui.html).
- **Made for Wayland**: capture goes through the screen-cast portal and PipeWire, on KDE Plasma, GNOME and wlroots
  compositors (Hyprland included). You pick the screen once. SteamOS Game Mode (gamescope) works without the portal;
  see [SteamOS](https://lightmime.pataar.nl/docs/steamos.html).
- **Looks past black bars**: letterboxed films and 16:9 video on an ultrawide screen leave black bars; lightmime
  leaves them out, so the outer lights follow the picture. See [Tuning](https://lightmime.pataar.nl/docs/tuning.html).
- **Keybindings and status bars**: `lightmime toggle` and a Waybar module through `lightmime status --waybar --follow`.
  See [Hyprland and Omarchy](https://lightmime.pataar.nl/docs/hyprland.html).
- **Headless if you like**: `lightmime run` as a [systemd user service](https://lightmime.pataar.nl/docs/background.html).
- **Home Assistant, optionally**: turn on MQTT and lightmime appears as a device with a sync switch, an area select, a
  status sensor and sliders. See [Home Assistant](https://lightmime.pataar.nl/docs/home-assistant.html).
- **Light on resources**: one Rust binary that scales each frame down to 64×36 pixels before touching it. While syncing
  at 30 fps it uses about 1 % of one CPU core and 69 MB of memory, most of it shared with the compositor
  ([measurement](https://lightmime.pataar.nl/docs/comparison.html#resource-use)).

## Works on

Any Linux desktop with PipeWire and an `xdg-desktop-portal` backend that offers screen casting. lightmime uses nothing
desktop-specific; these are the backends for the common desktops:

| Desktop | Portal backend |
|---|---|
| GNOME | `xdg-desktop-portal-gnome` |
| KDE Plasma | `xdg-desktop-portal-kde` |
| Hyprland, Omarchy | `xdg-desktop-portal-hyprland`; see [Hyprland and Omarchy](https://lightmime.pataar.nl/docs/hyprland.html) |
| Sway, river and other wlroots compositors | `xdg-desktop-portal-wlr` |
| X11 sessions | the desktop's portal, when it offers screen casting |

On the Hue side you need a bridge (the square, second-generation one) with an
[entertainment area](https://lightmime.pataar.nl/docs/bridge.html#entertainment-areas) set up in the Hue app, or
[Bifrost](https://lightmime.pataar.nl/docs/bridge.html#without-a-hue-bridge) in its place. Releases
are built for x86_64 and aarch64.

## Install

```sh
flatpak install --user https://lightmime.pataar.nl/flatpak/lightmime.flatpakref
```

This adds lightmime's Flatpak repository, so `flatpak update` brings new releases; the runtime comes from Flathub.

A `.deb` for Debian and Ubuntu, release binaries and building from source are under [Install](https://lightmime.pataar.nl/docs/install.html). Then follow
the [Quickstart](https://lightmime.pataar.nl/docs/quickstart.html): pair, choose an area, press Start.

You don't need a Hue Sync Box or a Hue account: lightmime pairs with the bridge on your network. The `.deb` and the
release tarballs need glibc 2.39 or newer; the Flatpak runs anywhere Flatpak does.

## From the command line

```sh
lightmime pair --host 192.168.1.20   # press the bridge's link button when asked
lightmime areas                      # list entertainment areas
lightmime use-area "TV area"         # pick one
lightmime test                       # 8-second colour sweep, no screen capture
lightmime run --start                # capture and sync until Ctrl-C
lightmime gui                        # the window and tray icon
lightmime toggle                     # start or stop the running lightmime, for a keybinding
```

See the [CLI reference](https://lightmime.pataar.nl/docs/cli.html) and [Configuration](https://lightmime.pataar.nl/docs/configuration.html).

## Desktop integration

The Flatpak and the `.deb` bring their launcher entry and icons. For a binary or source install, add them for the launcher entry,
window icon and tray icon:

```sh
install -Dm644 contrib/io.github.pataar.lightmime.desktop ~/.local/share/applications/io.github.pataar.lightmime.desktop
cp -r assets/icons/hicolor ~/.local/share/icons/
```

## How it works

1. **Capture**: ScreenCast portal → PipeWire node → GStreamer
   (`pipewiresrc ! videoscale ! videoscale ! videoconvert`) → 64×36 RGB frames,
   averaged in linear light over a 256×144 sample grid.
2. **Mapping**: black bars around the picture are left out; each entertainment
   channel samples the region matching its position in the area
   (x = left/right, z = bottom/top, stretched so the outermost lights sample
   the screen's edges), averaged in linear light, then saturation,
   smoothing and brightness are applied.
3. **Streaming**: the area is started through the CLIP v2 API, then HueStream
   v2 messages go out over DTLS 1.2 (PSK, `PSK-AES128-GCM-SHA256`) to UDP port
   2100, one datagram per frame.

More in [How it works](https://lightmime.pataar.nl/docs/how-it-works.html).

## Build your own frontend

The engine is a separate crate, [`lightmime-core`](crates/lightmime-core/README.md), with no user interface: capture,
colour mapping, pairing, area listing and streaming behind a small `Engine` handle. The bundled window, daemon and CLI
use nothing else, so a GTK, Qt or web frontend can do the same.
[`examples/minimal.rs`](crates/lightmime-core/examples/minimal.rs) pairs, picks an area and syncs in about 70 lines.

## Compared with Hue Sync and other tools

Philips' [Hue Sync](https://www.philips-hue.com/en-us/explore-hue/blog/sync-with-pc) desktop app runs on Windows and
macOS. lightmime streams to the same entertainment areas over the same Entertainment API, on Linux. It follows the
picture only; Hue Sync's music mode has no counterpart.

Among the open-source tools for Hue on Linux:

| | lightmime | [Lumux](https://github.com/enginkirmaci/lumux) | [HyperHDR](https://github.com/awawa-dev/HyperHDR) |
|---|---|---|---|
| Written in | Rust | Python (GTK4 / libadwaita) | C++ |
| Lights | Philips Hue | Philips Hue | Hue, LIFX, WLED, Home Assistant lights, LED strips over serial/SPI, and more |
| Screen capture on Wayland | Portal + PipeWire | Portal | Portal + PipeWire, also USB HDMI grabbers |
| Leaves out black bars | Yes | Yes | Yes |
| Interface | Window, tray, CLI | Window, tray | Web interface |
| Runs headless | Yes, also as a systemd user service | No | Yes, but PipeWire capture needs it to run as a user app, not a system service |
| Home Assistant | MQTT discovery | No | MQTT |
| Platforms | Linux | Linux | Linux, Windows, macOS |

[Hyperion](https://github.com/hyperion-project/hyperion.ng), which HyperHDR was forked from, also drives Hue
entertainment areas; its Wayland capture is in nightly builds for now. Pick HyperHDR if you drive LED strips, use an
HDMI grabber or want HDR tone mapping (Hyperion covers the first two as well); they do much more. lightmime does one
thing, Hue sync from a Linux desktop, with as little setup and overhead as possible. More in
[Compared with other tools](https://lightmime.pataar.nl/docs/comparison.html).

## Contributing

Bug reports and pull requests are welcome; see [CONTRIBUTING.md](CONTRIBUTING.md). [AGENTS.md](AGENTS.md) describes
the architecture, protocol notes and the Home Assistant contract. Logo, icons and colours are in
[`assets/brand/`](assets/brand/README.md).

## Licence

Licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option. lightmime is not
affiliated with Signify or Philips Hue.
