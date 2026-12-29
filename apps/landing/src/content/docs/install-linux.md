---
title: Install on Linux
nav: Linux
description: Install Sajilo on Ubuntu, Debian, Mint, Fedora, openSUSE, Arch and other 64-bit Linux, find it in your top bar, and use it on a tiling window manager.
section: start
order: 3
---

Sajilo runs on **64-bit (x86_64) Linux**, on **Ubuntu 22.04 or newer** and distributions of the same age or later. Pick the package for your system:

| Package | Use it on |
|---|---|
| **.deb** | Ubuntu, Debian, Linux Mint, Pop!_OS, Zorin, elementary |
| **.rpm** | Fedora, openSUSE |
| **AppImage** | Arch, Manjaro, EndeavourOS, and anything else |

## Quick install

One command picks the right package for your distribution and installs it:

```bash
curl -fsSL https://sajilo.fyi/install/linux | sh
```

It installs the **.deb** with `apt` on Debian, Ubuntu, Mint and their family, the **.rpm** with `dnf` or `zypper` on Fedora and openSUSE, and **sajilo-bin** from the AUR on Arch when `yay` or `paru` is installed and the package is on the AUR. Anywhere else it puts the **AppImage** in `~/.local/bin` and adds Sajilo to your applications menu. The .deb and .rpm ask for your password, since they install for the whole system.

Rather see what it does first? [Read the script](/install/linux), or install by hand below.

## With the .deb

[Download the .deb](/dl/linux-deb) (**Sajilo-linux-amd64.deb**), then install it from the folder you saved it in:

```bash
sudo apt install ./Sajilo-linux-amd64.deb
```

`apt` installs what Sajilo needs along with it. Open **Sajilo** from your applications menu.

## With the .rpm

[Download the .rpm](/dl/linux-rpm) (**Sajilo-linux-x86_64.rpm**), then install it from the folder you saved it in.

On Fedora:

```bash
sudo dnf install ./Sajilo-linux-x86_64.rpm
```

On openSUSE:

```bash
sudo zypper install ./Sajilo-linux-x86_64.rpm
```

Either one installs what Sajilo needs along with it.

## With the AppImage

[Download the AppImage](/dl/linux-appimage) (**Sajilo-linux-x86_64.AppImage**), make it executable, and run it:

```bash
chmod +x Sajilo-linux-x86_64.AppImage
./Sajilo-linux-x86_64.AppImage
```

If it complains about **FUSE**, install `libfuse2` (on Ubuntu 24.04 the package is called `libfuse2t64`; on Arch, `sudo pacman -S fuse2`).

## On Arch, Manjaro and EndeavourOS

Use the AppImage. The [quick install](#quick-install) command sets it up for you: it puts it in `~/.local/bin` and adds Sajilo to your applications menu. It needs FUSE:

```bash
sudo pacman -S fuse2
curl -fsSL https://sajilo.fyi/install/linux | sh
```

An AUR package, **sajilo-bin**, is on its way but not published yet, so `yay -S sajilo-bin` or `paru -S sajilo-bin` answers *could not find all required packages* for now. Once it's on the AUR, the quick install uses it automatically when `yay` or `paru` is installed.

## Finding Sajilo in your top bar

Sajilo puts a **Nepal flag** in your panel, in the area where other apps put their icons. On Ubuntu the Nepali date shows beside it. (You can switch the flag for Sajilo's own icon in **Settings → Display → Menu bar**.)

- **Ubuntu, KDE, Cinnamon, Xfce, MATE and Budgie** show it straight away.
- **Other GNOME desktops** (Fedora, Debian, plain GNOME) need the **AppIndicator and KStatusNotifierItem Support** extension. Install it from GNOME Extensions, then log out and back in.

**Click the flag** to open Sajilo, and click it again to close it. **Right-click** it for a menu with **Open Sajilo** and **Quit Sajilo**. On Ubuntu and other GNOME desktops a single click opens that menu instead, so choose **Open Sajilo** there, or **double-click** the flag to open Sajilo straight away. To close it, you can also click anywhere else or press **Esc**. To keep it on screen and move it around, use the [pin](/docs/first-steps#keeping-it-open).

> **No top bar icon at all?** Sajilo still works: opening it from your applications menu always brings up its window.

## On a tiling window manager

Sajilo works on i3, sway, Hyprland, niri and other tiling window managers. Its windows have a fixed size, which most of them float by themselves instead of tiling.

With no top bar to click, open it from a **keyboard shortcut** instead. `sajilo-desktop --toggle` opens Sajilo, and running it again closes it. For example:

```bash
# i3 or sway: ~/.config/i3/config or ~/.config/sway/config
bindsym $mod+n exec sajilo-desktop --toggle

# Hyprland: ~/.config/hypr/hyprland.conf
bind = $mainMod, N, exec, sajilo-desktop --toggle
```

```kdl
// niri: ~/.config/niri/config.kdl, inside binds { }
Mod+N { spawn "sajilo-desktop" "--toggle"; }
```

Waybar, swaybar, i3bar and polybar show Sajilo's flag in their tray, if your bar has a tray enabled, and a click on it opens Sajilo. (For the AppImage, use the AppImage's path instead of `sajilo-desktop`.)

### Turning on polybar's tray

In `~/.config/polybar/config.ini`, on **polybar 3.7 or newer**, add a tray module:

```ini
[module/tray]
type = internal/tray
```

Then add `tray` to a module list your bar already has:

```ini
[bar/example]
modules-right = date tray
```

On **older versions**, set the tray's place in your bar's section instead:

```ini
[bar/example]
tray-position = right
```

Restart polybar, and the flag appears. It shows without the date beside it, since polybar gives each app only an icon's space. Only one tray can run at a time, so if you use several bars, turn it on in one.

### Keep it floating, under your bar

On Wayland (sway, Hyprland, niri), the compositor decides where every window opens, and apps can't choose. So Sajilo can't put itself under its icon there, and a pinned Sajilo opens where the compositor says, not where you left it. A window rule fixes both. Sajilo's title is `Sajilo`, and `Sajilo Mini` while the [mini view](/docs/make-it-yours) is on.

**sway** (`~/.config/sway/config`) or **i3**:

```bash
for_window [title="^Sajilo$"] floating enable, sticky enable
```

`sticky` keeps it on every workspace. On i3, which runs on X11, Sajilo places itself under the tray icon, so the rule is only needed if i3 tiles it.

**Hyprland** (`~/.config/hypr/hyprland.conf`):

```bash
windowrulev2 = float, title:^(Sajilo)$
windowrulev2 = move 1500 56, title:^(Sajilo)$
windowrulev2 = noborder, title:^(Sajilo)$
windowrulev2 = pin, title:^(Sajilo)$
```

For `move`, use your screen's width minus about 420 for the first number, and your bar's height plus a little for the second. `pin` shows it on every workspace.

**niri** (`~/.config/niri/config.kdl`):

```kdl
window-rule {
    match title="^Sajilo$"
    open-floating true
    default-floating-position x=16 y=8 relative-to="top-right"
    focus-ring { off; }
    border { off; }
}
```

Floating windows need niri 25.01 or newer.

### Mini view on a tiling setup

Most tiling window managers ignore an app's own resizing, so pressing **Mini view** can leave the small strip inside a full-size window. From version 0.1.34 the window is titled `Sajilo Mini` while the mini view is on, so you can give it a rule of its own. The rules above match `Sajilo` exactly, so they don't catch it.

**Hyprland**:

```bash
windowrulev2 = float, title:^(Sajilo Mini)$
windowrulev2 = size 320 72, title:^(Sajilo Mini)$
windowrulev2 = pin, title:^(Sajilo Mini)$
```

**sway** or **i3**:

```bash
for_window [title="^Sajilo Mini$"] floating enable, sticky enable, resize set 320 72
```

**niri**:

```kdl
window-rule {
    match title="^Sajilo Mini$"
    open-floating true
    default-column-width { fixed 320; }
    default-window-height { fixed 72; }
}
```

Some window managers only apply a size rule when a window first opens. If the strip stays large after you switch to mini view, quit Sajilo and open it again: it reopens in mini view and the rule applies.

### Reminders on a tiling setup

Full desktops like GNOME and KDE have all of this built in. A bare window manager may be missing a piece:

- **Use card reminders** (the default). They're Sajilo's own small window and need nothing else. The **Notification** style needs a notification daemon such as `dunst` or `mako` running.
- **Rounded corners look square or black?** The card is see-through at its corners, which needs a compositor (`picom` on i3; sway and Hyprland have one built in). Without one it still works, it just looks boxier.
- **No chime?** Sajilo plays it with `paplay`, `pw-play` or `aplay`, whichever is installed. Almost every distro ships one; if yours doesn't, install `pipewire` or `pulseaudio-utils`.

## When it's installed

Sajilo opens by itself the first time and then starts when you log in. You can turn that off in **Settings › Display › Startup › Launch at login**.

Next: [what's where in Sajilo](/docs/first-steps).
