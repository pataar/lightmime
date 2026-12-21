<!-- title: Window and tray icon - lightmime -->
<!-- description: The lightmime window and tray icon: pair with the bridge, choose an area, watch a live map of the lights and tune brightness, smoothing and saturation while syncing. -->

# Window and tray

`lightmime gui` opens the window and puts an icon in the tray. The app launcher entry and
`flatpak run io.github.pataar.lightmime` do the same.

<img class="screenshot" src="images/window-light.png#gh-light-mode-only" alt="The lightmime window">
<img class="screenshot" src="images/window-dark.png#gh-dark-mode-only" alt="The lightmime window">

The window follows your desktop's light or dark style, and its reduced motion setting. From top to bottom:

- **Room**: the screen with a dot for each light of the chosen area where it samples the picture. While syncing, the
  dots and the glow around them have the colours the lights show right now; hover a dot to see which light it is.
- **Status**: whether lightmime is syncing, to which area and at what frame rate, and the **Start**/**Stop** button.
  After an error, the message shows here; **Try again** starts again.
- **Entertainment area**: the bridge's [areas](bridge.md#entertainment-areas), each with a small map of its lights;
  click one to sync to it. Switching areas while syncing restarts the sync on the new one. The arrow reloads the list
  after you change areas in the Hue app.
- **Brightness**, **Smoothing** and **Saturation**: see [Tuning](tuning.md); hover a name for a hint. Changes apply to
  the next frame and are saved. The mark under Saturation is 100 %, the screen's own colours.
- **Start at login**: starts lightmime in the tray (`lightmime gui --hidden`) when you log in. Syncing waits for you,
  or for Home Assistant, unless you also turn on **Start syncing at login** (adds `--start`). The Flatpak asks the desktop for this through the Background portal; a native install
  writes `~/.config/autostart/io.github.pataar.lightmime.desktop`.
- **Bridge**, at the bottom: the paired bridge and **Forget**.

Until a bridge is paired, the window shows only the [pairing](bridge.md#pairing) form.

## Tray

The tray icon's menu shows the current state and has **Start syncing** or **Stop syncing**, **Open lightmime** and
**Quit**. Clicking the icon opens the window.

Closing the window keeps lightmime running in the tray, so syncing carries on. **Quit** stops syncing, releases the
area on the bridge and exits.

The tray uses the StatusNotifierItem protocol. KDE Plasma, Cinnamon, XFCE, Budgie, waybar and most other panels
show it. Stock GNOME does not: install the
[AppIndicator and KStatusNotifierItem Support](https://extensions.gnome.org/extension/615/appindicator-support/)
extension (Ubuntu ships it). Without a tray, closing the window quits lightmime.

Starting lightmime again while it runs, from the app launcher for instance, brings the running window forward rather
than opening a second copy. `lightmime show`, `toggle` and `status` reach the running app from a terminal, a
keybinding or a status bar: see [Hyprland and Omarchy](hyprland.md).

## Options

```sh
lightmime gui --hidden   # start in the tray only (ignored when there is no tray)
lightmime gui --start    # start syncing right away
```

If [MQTT](home-assistant.md) is enabled, the window process also runs the Home Assistant bridge, so there is no need
for a separate `lightmime run` next to it. Don't run both: only one of them can stream to the area.
