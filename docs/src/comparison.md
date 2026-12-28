<!-- title: lightmime compared with Hue Sync, Lumux, Hyperion and HyperHDR - lightmime -->
<!-- description: How lightmime compares with Philips Hue Sync, Lumux, Hyperion and HyperHDR for syncing Hue lights with a Linux screen, and its measured CPU and memory use. -->

# Compared with other tools

## Hue Sync

[Hue Sync](https://www.philips-hue.com/en-us/explore-hue/blog/sync-with-pc) is Philips' own free
desktop app for syncing Hue lights with a computer screen. It runs on Windows and macOS; there is no Linux version.
lightmime fills that gap. Both stream to an entertainment area over the bridge's Entertainment API, so they need the
same setup in the Hue app and drive the lights the same way.

| | lightmime | Hue Sync |
|---|---|---|
| Platforms | Linux (Wayland and X11) | Windows, macOS |
| Syncs to | The picture on one screen or window | Video, games and music |
| Also runs as | A [systemd user service](background.md), a [CLI](cli.md) with D-Bus control, a [Home Assistant](home-assistant.md) device | A desktop app |
| Source | Open source, MIT or Apache-2.0 | Closed source |

lightmime has no counterpart to Hue Sync's music mode: it follows the picture only.

## Resource use

lightmime is one native binary with no interpreter, browser engine or web server. The compositor copies the screen
into PipeWire at no more than 60 fps; lightmime drops frames above the sync rate and scales each one down to 64 × 36
pixels before converting it, so colour mapping only ever looks at 2,304 pixels a frame. See [How it works](how-it-works.md).

Measured with `lightmime run` syncing a 3440 × 1440 desktop to a four-light area at 30 fps, with the
[Home Assistant](home-assistant.md) bridge on, on an AMD Ryzen 9 5900XT, over 60 seconds of a full-screen video:

| | |
|---|---|
| CPU | about 1.2 % of one core (1.1 % user, 0.1 % system) |
| Memory | 69 MB resident, 45 MB proportional set size: 10 MB of its own, the rest mostly the screen's frames, which it maps from memory shared with the compositor |
| Binary | 12.5 MB headless, 40 MB with the window and tray (stripped) |

To check it on your own machine while syncing:

```sh
pid=$(pgrep -x lightmime)
grep VmRSS /proc/$pid/status
top -p $pid
```

Lowering `fps` in [Tuning](tuning.md) lowers CPU use further.

## Lumux, Hyperion and HyperHDR

[Lumux](https://github.com/enginkirmaci/lumux), [Hyperion](https://github.com/hyperion-project/hyperion.ng) and
[HyperHDR](https://github.com/awawa-dev/HyperHDR) are the best-known other open-source ways to sync Hue lights with a
Linux screen.

| | lightmime | Lumux | HyperHDR |
|---|---|---|---|
| Written in | Rust | Python, GTK4 / libadwaita | C++ |
| Lights | Philips Hue | Philips Hue | Hue, LIFX, WLED, Home Assistant lights, LED strips over serial or SPI, and more |
| Screen capture on Wayland | Portal + PipeWire | Portal | Portal + PipeWire, also USB HDMI grabbers |
| Leaves out black bars | Yes | Yes | Yes |
| Interface | Window, tray icon, CLI | Window, tray icon | Web interface |
| Runs headless | Yes, also as a [systemd user service](background.md) | No | Yes, but PipeWire capture needs it to run as a user application, not a system service |
| Home Assistant | MQTT discovery | No | MQTT |
| Platforms | Linux | Linux | Linux, Windows, macOS |
| Install | Flatpak, binaries, crates.io | Flathub, from source with pip | Packages, binaries |
| Licence | MIT or Apache-2.0 | MIT | MIT |

lightmime is also reported to work without a Hue bridge, through [Bifrost](bridge.md#without-a-hue-bridge) and
Zigbee2MQTT. Bifrost emulates a bridge, so the other tools may work with it too; we have not tested that.

**Lumux** is the closest in scope: a GTK desktop app for Hue entertainment areas on Wayland, on Flathub. It
processes frames in Python; its README suggests lowering the capture resolution and frame rate if CPU use is high.

**Hyperion** (hyperion.ng) is the ambient-lighting server HyperHDR was forked from: many kinds of lights, a web
interface, and Hue entertainment areas over the bridge's API v2. It runs on Linux, Windows and macOS. Its screen
capture through the screen-cast portal and PipeWire, which Wayland needs, was merged in November 2026 and is in its
nightly builds, not yet in a stable release.

**HyperHDR** is an ambient-lighting server for many kinds of lights and capture sources, with HDR tone mapping, an
LED layout editor and a web interface. If you drive LED strips, capture a TV through an HDMI grabber or need HDR
handling, use HyperHDR; it does far more than lightmime.

lightmime does one thing: Hue sync from a Linux desktop, with little setup and as little overhead as possible.
