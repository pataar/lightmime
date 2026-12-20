<!-- title: Install lightmime on Linux: Flatpak, .deb, binary or Cargo - lightmime -->
<!-- description: Install lightmime from its Flatpak repository, a .deb, a release tarball, crates.io or source, on x86_64 and aarch64, with the packages each Linux distribution needs. -->

# Install

| Channel | How |
|---|---|
| Flatpak repository | `flatpak install --user https://lightmime.pataar.nl/flatpak/lightmime.flatpakref`, see [below](#flatpak) |
| Flatpak bundle | `lightmime-<arch>.flatpak` from the [latest release](https://github.com/pataar/lightmime/releases/latest) |
| Debian, Ubuntu | `lightmime-<arch>.deb` from the [latest release](https://github.com/pataar/lightmime/releases/latest), see [below](#debian-and-ubuntu) |
| Binary | `lightmime-<arch>-unknown-linux-gnu.tar.xz` from the [latest release](https://github.com/pataar/lightmime/releases/latest), see [below](#binary) |
| crates.io | `cargo install --locked lightmime`, see [below](#from-source) |
| From source | `cargo install --path crates/lightmime`, see [below](#from-source) |

Releases are built for x86_64 and aarch64.

## Flatpak

lightmime has its own Flatpak repository, so it installs as a desktop app and `flatpak update` (or your software
centre) brings each new release. The Freedesktop runtime it needs comes from Flathub. One command adds the
repository and installs lightmime:

```sh
flatpak install --user https://lightmime.pataar.nl/flatpak/lightmime.flatpakref
```

Opening [lightmime.flatpakref](https://lightmime.pataar.nl/flatpak/lightmime.flatpakref) with GNOME Software or
Discover does the same. To add the repository by hand instead:

```sh
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak remote-add --user --if-not-exists lightmime https://lightmime.pataar.nl/flatpak/lightmime.flatpakrepo
flatpak install --user lightmime io.github.pataar.lightmime
```

`flatpak run io.github.pataar.lightmime` opens the window; with arguments it is the `lightmime` command, for example
`flatpak run io.github.pataar.lightmime areas`.

> [!TIP]
> Link the command Flatpak exports to get a plain `lightmime`, which also works in scripts and keybindings:
>
> ```sh
> mkdir -p ~/.local/bin
> ln -s ~/.local/share/flatpak/exports/bin/io.github.pataar.lightmime ~/.local/bin/lightmime
> ```
>
> `~/.local/bin` has to be on your `PATH`. For a system-wide install, link
> `/var/lib/flatpak/exports/bin/io.github.pataar.lightmime` instead.

The Flatpak keeps its config in `~/.var/app/io.github.pataar.lightmime/config/lightmime/`. It may use the network
(to reach the bridge and, if enabled, the MQTT broker), the display and the GPU. Screen capture needs no extra
permission: the desktop's screen-cast portal asks you which screen to share.

A single release can also be installed from its bundle, without the repository. It does not update itself:

```sh
flatpak install --user lightmime-x86_64.flatpak
```

## Debian and Ubuntu

Each release has a `.deb` for Debian 13, Ubuntu 24.04 and later. apt installs the libraries it needs, the launcher
entry, the icons and a systemd user unit for `lightmime run`. It does not update itself; for updates, use the
[Flatpak](#flatpak).

```sh
curl -LO https://github.com/pataar/lightmime/releases/latest/download/lightmime-x86_64.deb
sudo apt install ./lightmime-x86_64.deb
```

On 64-bit Arm, take `lightmime-aarch64.deb`. To install a new release, do the same again
with its `.deb`.

## Binary

Each release has a tarball with the `lightmime` binary, the licences and the files from `contrib/`. It needs glibc 2.39
or newer (Ubuntu 24.04, Debian 13, Fedora 40 and later; Arch and other rolling releases); on an older distribution, use
the [Flatpak](#flatpak) or [build from source](#from-source). The binary links against your system's libraries, so
install these first:

| Distribution | Packages |
|---|---|
| Arch, CachyOS, Manjaro | `gstreamer gst-plugins-base gst-plugin-pipewire openssl libxkbcommon-x11` |
| Fedora | `gstreamer1 gstreamer1-plugins-base pipewire-gstreamer openssl libxkbcommon-x11` |
| Debian, Ubuntu | `libgstreamer1.0-0 gstreamer1.0-plugins-base gstreamer1.0-pipewire libssl3 libxkbcommon-x11-0` |

```sh
tar -xJf lightmime-x86_64-unknown-linux-gnu.tar.xz
install -Dm755 lightmime-x86_64-unknown-linux-gnu/lightmime ~/.local/bin/lightmime
```

Then add the [launcher entry and icons](#desktop-integration).

## From source

You need a recent stable Rust (the version is pinned in `rust-toolchain.toml`; rustup picks it up) and the
development files of the libraries above:

| Distribution | Packages |
|---|---|
| Arch, CachyOS, Manjaro | `base-devel gstreamer gst-plugins-base gst-plugin-pipewire openssl libxkbcommon-x11 wayland` |
| Fedora | `gcc pkgconf gstreamer1-devel gstreamer1-plugins-base-devel pipewire-gstreamer openssl-devel libxkbcommon-x11-devel wayland-devel fontconfig-devel` |
| Debian, Ubuntu | `build-essential pkg-config libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev gstreamer1.0-pipewire libssl-dev libxkbcommon-x11-dev libwayland-dev libfontconfig-dev` |

```sh
cargo install --locked lightmime
```

or from a checkout:

```sh
git clone https://github.com/pataar/lightmime
cd lightmime
cargo install --locked --path crates/lightmime
```

For a machine that only runs headless (no window or tray), leave the GUI out:

```sh
cargo install --locked lightmime --no-default-features
```

## Desktop integration

The Flatpak and the `.deb` bring their own launcher entry and icons. For a binary or source install, add them yourself so the app
shows up in the launcher and the window and tray get their icons:

```sh
install -Dm644 contrib/io.github.pataar.lightmime.desktop ~/.local/share/applications/io.github.pataar.lightmime.desktop
cp -r assets/icons/hicolor ~/.local/share/icons/
```

## Uninstall

```sh
flatpak uninstall --user io.github.pataar.lightmime   # Flatpak; add --delete-data to remove its config
sudo apt remove lightmime                             # .deb
rm ~/.local/bin/lightmime                             # binary or source install
```

Your settings stay in `~/.config/lightmime/` (or the Flatpak's directory above). The app key lightmime registered on the bridge
stays there; it does no harm.
