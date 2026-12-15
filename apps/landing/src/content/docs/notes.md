---
title: Notes
description: Quick notes kept on your computer, with a note for every day, a quick note from any app on a shortcut you record, folders, checklists, links between notes, and Nepali typing in English letters.
section: features
order: 14.5
screen: /notes?open=welcome
---

**Notes** is a place to write things down without opening another app. Find it on the tab bar or under **More**. Notes are kept on your computer as plain Markdown files.

## Jot something down

The box at the top of the list says **Jot into today's note…**. Type and press **Add**: the line goes into **today's note**, in the **Daily** folder, so a day's scraps end up together under its date.

## Quick note, from any app

**Quick note** opens a one-line box over whatever you're working in, so a thought can be written down without opening Sajilo. Type and press **Enter**: the line goes into **today's note** and the box closes. **Tab** switches where it goes, to a pinned or recent note instead. Start a line with `[]` to add it as a checklist item, and **Esc** closes the box without saving.

Open it with the **Quick note** button in the Notes window (the expand button beside a note opens it), or give it a keyboard shortcut:

1. Open **Settings › System**.
2. Under **Quick note**, click **Record**.
3. Hold two keys like **Ctrl** and **Alt** (**⌃** and **⌥** on a Mac) and press a letter, for example **Ctrl + Alt + N**.

The shortcut is off until you record one. **Change** records a new one, and **×** turns it off. Sajilo won't take keys other apps rely on: it needs two of **Ctrl**, **Alt**, **Shift** and **⌘** or **Win** (or one with an F-key), and leaves **Esc**, **Enter**, **Tab** and **Backspace** alone. If another app already uses the keys you pressed, Settings says so; record different ones.

On Linux with Wayland, apps can't listen for keys over other apps. Add a shortcut in your desktop's own keyboard settings that runs `sajilo-desktop --quick-note`.

## Write a note

Click the pencil for a **New note**. The first line is its title; write anything after it. Notes save as you type.

The **Format** menu adds a **Heading**, **Bold**, a **Checklist** or a **Link a note**:

- Type `[]` and a space to start a checklist item.
- `[[Title]]` links to the note with that title, and makes it if there isn't one. A linked note shows where it is **Linked from**.

**Pin** keeps a note at the top of the list. From **More** in an open note you can **Move to** another folder, **Copy as text** to paste into a message, **Remove ticked items** from a checklist, or **Move to Trash**.

## Folders

Notes start with three folders: **Daily**, **Office** and **Personal**. The chips along the top of the list switch between them, and **All** shows every note. Add your own with **New folder**, or rename and delete folders.

## Type Nepali in English letters

Turn on **Type Nepali in English letters** (the **ने** button) and type as you would say it: `mero naam` becomes **मेरो नाम** as you type. It's the same typing as the [Nepali typing tool](/docs/tools).

## Search

The search button finds notes by their title or text. If nothing matches, it offers to make a **New note** with what you typed.

## Trash

A deleted note goes to the **Trash** and stays there for **30 days**, then goes for good. Open the Trash to **Put back** a note, **Delete now**, or **Empty Trash**.

Don't need Notes? Right-click its tab and choose **Hide**, or use **Arrange tabs…** in Settings.
