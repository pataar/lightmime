<!-- title: Sync Hue lights only while a game or app runs on Linux - lightmime -->
<!-- description: Start Philips Hue screen sync when a Steam game, a GameMode game or any other program starts on Linux, and stop it when the program exits. -->

# Sync with games and apps

Sync your Hue lights only while a Steam game, a video player or another program runs on Linux. lightmime does not watch
for programs itself, but `lightmime start` and `lightmime stop` can wrap one.

Keep lightmime running, in the [tray](gui.md) or as a [service](background.md#as-a-systemd-user-service), and answer
the screen picker once beforehand. With the Flatpak, write `flatpak run io.github.pataar.lightmime` instead of
`lightmime`, or [link the command](install.md#flatpak); if it is not found, use its full path.

## Steam

For one game, set its launch options (**Properties → General**) to:

```sh
lightmime start; %command%; lightmime stop
```

## GameMode

For every game that uses [GameMode](https://github.com/FeralInteractive/gamemode), add this to `~/.config/gamemode.ini`:

```ini
[custom]
start=lightmime start
end=lightmime stop
```

## Other programs

For any other program, use a small script, here for mpv:

```sh
#!/bin/sh
lightmime start
mpv "$@"
lightmime stop
```

## Limits

`lightmime stop` always stops syncing, also when you started it by hand or another wrapped program is still running.
A program that hands over to another process and exits, as some game launchers do, stops the sync too early.
