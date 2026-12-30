---
title: Install on macOS
nav: macOS
description: Install Sajilo on a Mac, allow it past Apple's warning, and find it in your menu bar.
section: start
order: 2
moved:
  install: "#download"
  when-its-installed: "#find-sajilo"
---

## Download

<div class="steps">

### Get the file for your Mac

[Mac with Apple chip (M1 or newer)](/dl/macos-arm64) [Intel Mac](/dl/macos-x64)

Not sure which you have? Open  → **About This Mac** and look at **Chip** or **Processor**.

### Drag Sajilo onto Applications

Open the `.dmg` you downloaded, then drag **Sajilo** onto the **Applications** shortcut.

![Dragging Sajilo onto the Applications shortcut](/assets/install/0-drag-to-applications.png)

</div>

## Allow it the first time

> **Honestly:** Apple charges $99 a year for a developer account, and I'm too broke for that right now. Without one, macOS doesn't recognise Sajilo and blocks it at first, so you have to allow it by hand, again after each update.
>
> That fee is a big part of why I'm asking for momo. If you'd like to help, [buy me a momo](https://buymemomo.com/adarsha).

<div class="steps">

### Open Sajilo, then click Done

Open it from Applications, Launchpad or Spotlight. macOS says **“Sajilo” Not Opened**. Click **Done**, not Move to Trash.

![The “Sajilo” Not Opened dialog](/assets/install/1-not-opened.png)

### Click Open Anyway

Go to **System Settings** → **Privacy & Security** and scroll down to **Security**. Next to *“Sajilo” was blocked to protect your Mac*, click **Open Anyway**.

![The Security section with the Open Anyway button](/assets/install/2-open-anyway.png)

### Confirm it's you

Click **Open Anyway** once more, then use Touch ID or your password.

![The confirmation dialog](/assets/install/3-confirm-open.png)

</div>

## Find Sajilo

<div class="steps">

### Click the date in your menu bar

Today's Nepali date is at the top of your screen. Click it to open Sajilo.

</div>

Sajilo starts with your Mac from now on, and has no Dock icon. Both can be changed in **Settings › Display › Startup**.

Next: [what's where in Sajilo](/docs/first-steps).

## Uninstall

1. In Sajilo, turn off **Settings › Display › Startup › Launch at login**.
2. Quit Sajilo with the **power button** at the top right of the **Today** screen.
3. In Finder, open **Applications** and drag **Sajilo** to the Trash.

Your notes, plans and settings stay on your Mac, so they're there if you install Sajilo again.

<details>
<summary>Delete your Sajilo data too</summary>

This can't be undone once you empty the Trash. To keep a copy, [export a backup](/docs/settings#backup) before you uninstall.

In Finder, choose **Go › Go to Folder…**, paste each of these in turn, and move the **com.sajilo.app** folder it shows to the Trash:

- `~/Library/Application Support/com.sajilo.app` (your notes, plans and settings)
- `~/Library/WebKit/com.sajilo.app`
- `~/Library/Caches/com.sajilo.app`

</details>
