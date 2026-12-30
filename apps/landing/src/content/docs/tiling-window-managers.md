---
title: Tiling window managers
description: Use Sajilo on i3, sway, Hyprland, niri and other tiling window managers, with a shortcut to open it and rules to keep it floating.
section: help
order: 3
---

Sajilo works on i3, sway, Hyprland, niri and other tiling window managers. Its windows have a fixed size, which most of them float by themselves instead of tiling.

## Open it from a shortcut

`sajilo-desktop --toggle` opens Sajilo, and running it again closes it. Bind it to a key:

<div class="pick" aria-label="Your window manager">
<section>

#### sway / i3

```bash title="~/.config/sway/config or ~/.config/i3/config"
bindsym $mod+n exec sajilo-desktop --toggle
```

</section>
<section>

#### Hyprland

```ini title="~/.config/hypr/hyprland.conf"
bind = $mainMod, N, exec, sajilo-desktop --toggle
```

</section>
<section>

#### niri

Inside `binds { }`:

```kdl title="~/.config/niri/config.kdl"
Mod+N { spawn "sajilo-desktop" "--toggle"; }
```

</section>
</div>

For the AppImage, use the AppImage's path instead of `sajilo-desktop`.

Waybar, swaybar, i3bar and polybar also show Sajilo's flag if your bar has a tray enabled, and a click on it opens Sajilo.

## Keep it floating, under your bar

On Wayland (sway, Hyprland, niri), the compositor decides where every window opens, and apps can't choose. So Sajilo can't put itself under its icon there, and a pinned Sajilo opens where the compositor says, not where you left it. A window rule fixes both:

<div class="pick" aria-label="Your window manager">
<section>

#### sway / i3

```bash title="~/.config/sway/config or ~/.config/i3/config"
for_window [title="^Sajilo$"] floating enable, sticky enable
```

`sticky` keeps it on every workspace. On i3, which runs on X11, Sajilo places itself under the tray icon, so the rule is only needed if i3 tiles it.

</section>
<section>

#### Hyprland

```ini title="~/.config/hypr/hyprland.conf"
windowrulev2 = float, title:^(Sajilo)$
windowrulev2 = move 1500 56, title:^(Sajilo)$
windowrulev2 = noborder, title:^(Sajilo)$
windowrulev2 = pin, title:^(Sajilo)$
```

For `move`, use your screen's width minus about 420 for the first number, and your bar's height plus a little for the second. `pin` shows it on every workspace.

</section>
<section>

#### niri

```kdl title="~/.config/niri/config.kdl"
window-rule {
    match title="^Sajilo$"
    open-floating true
    default-floating-position x=16 y=8 relative-to="top-right"
    focus-ring { off; }
    border { off; }
}
```

Floating windows need niri 25.01 or newer.

</section>
</div>

## Mini view

Most tiling window managers ignore an app's own resizing, so [mini view](/docs/make-it-yours#mini-view) can leave the small strip inside a full-size window. The window is titled `Sajilo Mini` while mini view is on, so give it a rule of its own:

<div class="pick" aria-label="Your window manager">
<section>

#### sway / i3

```bash title="~/.config/sway/config or ~/.config/i3/config"
for_window [title="^Sajilo Mini$"] floating enable, sticky enable, resize set 320 72
```

</section>
<section>

#### Hyprland

```ini title="~/.config/hypr/hyprland.conf"
windowrulev2 = float, title:^(Sajilo Mini)$
windowrulev2 = size 320 72, title:^(Sajilo Mini)$
windowrulev2 = pin, title:^(Sajilo Mini)$
```

</section>
<section>

#### niri

```kdl title="~/.config/niri/config.kdl"
window-rule {
    match title="^Sajilo Mini$"
    open-floating true
    default-column-width { fixed 320; }
    default-window-height { fixed 72; }
}
```

</section>
</div>

> **Strip still large?** Some window managers only apply a size rule when a window first opens. Quit Sajilo and open it again: it reopens in mini view and the rule applies.

This needs Sajilo 0.1.34 or newer. The rules above match `Sajilo` exactly, so they don't catch the mini view.

## Turn on polybar's tray

In `~/.config/polybar/config.ini`, on **polybar 3.7 or newer**, add a tray module:

```ini title="~/.config/polybar/config.ini"
[module/tray]
type = internal/tray
```

Then add `tray` to a module list your bar already has:

```ini title="~/.config/polybar/config.ini"
[bar/example]
modules-right = date tray
```

On **older versions**, set the tray's place in your bar's section instead:

```ini title="~/.config/polybar/config.ini"
[bar/example]
tray-position = right
```

Restart polybar, and the flag appears. It shows without the date beside it, since polybar gives each app only an icon's space. Only one tray can run at a time, so if you use several bars, turn it on in one.

## Reminders

Full desktops like GNOME and KDE have all of this built in. A bare window manager may be missing a piece:

- **Use card reminders** (the default). They're Sajilo's own small window and need nothing else. The **Notification** style needs a notification daemon such as `dunst` or `mako` running.
- **Rounded corners look square or black?** The card is see-through at its corners, which needs a compositor (`picom` on i3; sway and Hyprland have one built in). Without one it still works, it just looks boxier.
- **No chime?** Sajilo plays it with `paplay`, `pw-play` or `aplay`, whichever is installed. Almost every distro ships one; if yours doesn't, install `pipewire` or `pulseaudio-utils`.
