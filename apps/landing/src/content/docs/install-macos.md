---
title: Install on macOS
nav: macOS
description: Install Sajilo on a Mac and allow it past Gatekeeper, the one-time warning for apps from outside the App Store.
section: start
order: 2
---

Sajilo runs on Macs with **Apple Silicon** (M1 and newer) and on **Intel** Macs. Pick the matching download: if you're not sure, open  → **About This Mac** and look at **Chip** or **Processor**.

**Honestly:** Apple charges $99 a year for a developer account, and I'm too broke for that right now. Without one, macOS doesn't recognise Sajilo and blocks it at first, so you have to allow it by hand, again after each update. The steps are below.

That fee is a big part of why I'm asking for momo. If you'd like to help, [buy me a momo](https://buymemomo.com/adarsha).

## Install

1. Download Sajilo for your Mac, then open the `.dmg`:

   [Mac with Apple chip (M1 or newer)](/dl/macos-arm64) [Intel Mac](/dl/macos-x64)
2. Drag **Sajilo** onto the **Applications** shortcut.

![Dragging Sajilo onto the Applications shortcut](/assets/install/0-drag-to-applications.png)

## Allow it the first time

3. Open Sajilo from Applications, Launchpad or Spotlight. macOS says **“Sajilo” Not Opened**. Click **Done**, not Move to Trash.

![The “Sajilo” Not Opened dialog](/assets/install/1-not-opened.png)

4. Open **System Settings** → **Privacy & Security** and scroll down to **Security**. Next to *“Sajilo” was blocked to protect your Mac*, click **Open Anyway**.

![The Security section with the Open Anyway button](/assets/install/2-open-anyway.png)

5. Confirm **Open Anyway** once more, then use Touch ID or your password.

![The confirmation dialog](/assets/install/3-confirm-open.png)

## When it's installed

Sajilo lives in the **menu bar** at the top of the screen, showing today's Nepali date. Click the date to open it.

It starts with your Mac from now on; you can turn that off in **Settings › Display › Startup › Launch at login**. Sajilo has no Dock icon by default, because it's a menu-bar app; you can show one with **Settings › Display › Startup › Show Dock icon**.

Next: [what's where in Sajilo](/docs/first-steps).
