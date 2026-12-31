---
title: Install on Linux
nav: Linux
description: Install Sajilo on Ubuntu, Debian, Mint, Fedora, openSUSE, Arch and other 64-bit Linux, and find it in your top bar.
section: start
order: 3
moved:
  with-the-deb: "#ubuntu-and-debian"
  with-the-rpm: "#fedora"
  with-the-appimage: "#anything-else"
  on-arch-manjaro-and-endeavouros: "#arch"
  finding-sajilo-in-your-top-bar: "#find-sajilo"
  when-its-installed: "#find-sajilo"
  on-a-tiling-window-manager: /docs/tiling-window-managers
  turning-on-polybars-tray: /docs/tiling-window-managers#turn-on-polybars-tray
  keep-it-floating-under-your-bar: /docs/tiling-window-managers#keep-it-floating-under-your-bar
  mini-view-on-a-tiling-setup: /docs/tiling-window-managers#mini-view
  reminders-on-a-tiling-setup: /docs/tiling-window-managers#reminders
---

Sajilo needs **64-bit (x86_64) Linux**, from **Ubuntu 22.04** or the same age and newer.

## Quick install

One command picks the right package for your system and installs it:

```bash
curl -fsSL https://sajilo.fyi/install/linux | sh
```

<details>
<summary>What the command does</summary>

- **Debian, Ubuntu, Mint and their family:** installs the .deb with `apt`.
- **Fedora and openSUSE:** installs the .rpm with `dnf` or `zypper`.
- **Arch:** installs **sajilo-bin** from the AUR when `yay` or `paru` is installed and the package is on the AUR.
- **Anywhere else:** puts the AppImage in `~/.local/bin` and adds Sajilo to your applications menu.

The .deb and .rpm ask for your password, since they install for the whole system. You can [read the script](/install/linux) first.

</details>

## Install by hand

Download the package for your system, then run the command in the folder you saved it in.

<div class="pick" aria-label="Your distribution">
<section>

#### Ubuntu and Debian

[Download the .deb](/dl/linux-deb)

```bash
sudo apt install ./Sajilo-linux-amd64.deb
```

Also for Linux Mint, Pop!_OS, Zorin and elementary.

</section>
<section>

#### Fedora

[Download the .rpm](/dl/linux-rpm)

```bash
sudo dnf install ./Sajilo-linux-x86_64.rpm
```

</section>
<section>

#### openSUSE

[Download the .rpm](/dl/linux-rpm)

```bash
sudo zypper install ./Sajilo-linux-x86_64.rpm
```

</section>
<section>

#### Arch

Install FUSE, then let the quick install set up the AppImage:

```bash
sudo pacman -S fuse2
curl -fsSL https://sajilo.fyi/install/linux | sh
```

Also for Manjaro and EndeavourOS.

> **On the AUR soon.** The **sajilo-bin** package isn't published yet, so `yay -S sajilo-bin` or `paru -S sajilo-bin` answers *could not find all required packages* for now.

</section>
<section>

#### Anything else

[Download the AppImage](/dl/linux-appimage)

```bash
chmod +x Sajilo-linux-x86_64.AppImage
./Sajilo-linux-x86_64.AppImage
```

If it complains about **FUSE**, install `libfuse2` (`libfuse2t64` on Ubuntu 24.04).

</section>
</div>

## Find Sajilo

<div class="steps">

### Open it from your applications menu

Look for **Sajilo**. It also opens by itself the first time.

### Click the Nepal flag in your top bar

Click it again to close. On Ubuntu the Nepali date shows beside it.

<details>
<summary>There’s no flag</summary>

Ubuntu, KDE, Cinnamon, Xfce, MATE and Budgie show it straight away. Other GNOME desktops (Fedora, Debian, plain GNOME) need the **AppIndicator and KStatusNotifierItem Support** extension: install it from GNOME Extensions, then log out and back in.

Until then, opening Sajilo from your applications menu always brings up its window.

</details>

<details>
<summary>A click opens a menu instead</summary>

That's how Ubuntu and other GNOME desktops work. Choose **Open Sajilo** there, or **double-click** the flag to go straight to it. To close Sajilo, click anywhere else or press **Esc**.

</details>

</div>

Sajilo starts when you log in from now on. You can turn that off in **Settings › Display › Startup › Launch at login**.

On i3, sway, Hyprland or niri? See [tiling window managers](/docs/tiling-window-managers).

Next: [what's where in Sajilo](/docs/first-steps).

## Uninstall

First, in Sajilo, turn off **Settings › Display › Startup › Launch at login**, then quit with the **power button** at the top right of the **Today** screen. Then remove it:

<div class="pick" aria-label="Your distribution">
<section>

#### Ubuntu and Debian

```bash
sudo apt remove sajilo
```

</section>
<section>

#### Fedora

```bash
sudo dnf remove sajilo
```

</section>
<section>

#### openSUSE

```bash
sudo zypper remove sajilo
```

</section>
<section>

#### Arch

```bash
rm -f ~/.local/bin/sajilo-desktop \
  ~/.local/share/applications/sajilo-desktop.desktop \
  ~/.local/share/icons/hicolor/512x512/apps/sajilo.png
rm -rf ~/.local/share/gnome-shell/extensions/sajilo@sajilo.fyi
```

</section>
<section>

#### Anything else

If you used the quick install:

```bash
rm -f ~/.local/bin/sajilo-desktop \
  ~/.local/share/applications/sajilo-desktop.desktop \
  ~/.local/share/icons/hicolor/512x512/apps/sajilo.png
rm -rf ~/.local/share/gnome-shell/extensions/sajilo@sajilo.fyi
```

If you downloaded the AppImage yourself, delete that file.

</section>
</div>

Your notes, plans and settings stay on your computer, so they're there if you install Sajilo again.

<details>
<summary>Delete your Sajilo data too</summary>

This can't be undone. To keep a copy, [export a backup](/docs/settings#backup) before you uninstall.

```bash
rm -rf ~/.local/share/com.sajilo.app
```

</details>
