---
title: Notes
description: Quick notes kept on your computer, with a note for every day, sticky notes on the desktop, a full Notes window, a quick note from any app on a shortcut you record, folders, checklists, tables, images, a / menu, links between notes, find and replace, reminders, #tags, Markdown export, and Nepali typing in English letters.
section: features
order: 14.5
screen: /notes?open=welcome
also: [hotkey]
---

**Notes** is a place to write things down without opening another app. Find it on the tab bar or under **More**. Notes are kept on your computer as plain Markdown files.

## Jot something down

The box at the top of the list says **Jot into today's note…**. Type and press **Add**: the line goes into **today's note**, in the **Daily** folder, so a day's scraps end up together under its date.

## Quick note, from any app

**Quick note** opens a one-line box over whatever you're working in, so a thought can be written down without opening Sajilo. Type and press **Enter**: the line goes into **today's note** and the box closes. **Tab** switches where it goes, to a starred or recent note instead. Start a line with `[]` to add it as a checklist item, and **Esc** closes the box without saving.

Open it with the **Quick note** button in the Notes window (the expand button beside a note opens it), or give it a keyboard shortcut:

1. In **Notes**, click **Set shortcut** at the end of the box at the top.
2. Click **Record**.
3. Hold two keys like **Alt** and **Shift** (**⌥** and **⇧** on a Mac) and press a letter, for example **Alt + Shift + N**.

The shortcut is off until you record one. **Change** records a new one, and **×** turns it off. Sajilo won't take keys other apps rely on: it needs two of **Ctrl**, **Alt**, **Shift** and **⌘** or **Win** (or one with an F-key), and leaves **Esc**, **Enter**, **Tab** and **Backspace** alone. If another app already uses the keys you pressed, Sajilo says so; record different ones.

On Linux with Wayland, apps can't listen for keys over other apps. Add a shortcut in your desktop's own keyboard settings that runs `sajilo-desktop --quick-note`.

## Write a note

Click the pencil for a **New note**. The first line is its title; write anything after it. Notes save as you type.

The bar above a note adds a **subheading**, **bold**, *italic*, a **bulleted** or **numbered** list, a **checklist** or a **link to another note**. Select several lines first to turn them all into a list at once. **⌘B** and **⌘I** (**Ctrl+B**, **Ctrl+I**) work too, and you can type the Markdown yourself:

- `-` and a space starts a bullet, `1.` a numbered list, and `[]` a checklist item. **Tab** indents an item under the one above, **Shift+Tab** brings it back, and **Alt+↑** or **Alt+↓** moves a line up or down.
- `[[Title]]` links to the note with that title, and makes it if there isn't one. A linked note shows where it is **Linked from**.

## Insert anything with /

Type `/` at the start of a line, or press the **+** in the bar, for a menu of things to add: headings, lists, a checklist, a quote, a divider, a code block, a **table**, an **image**, **today's date** in Bikram Sambat and English, or **Add to day plans**, which sends the line to that day's [plans](/docs/day-plans). Keep typing after the `/` to narrow the list, and press **Enter** to pick.

## Tables

`/table` puts a small grid in the note that you type into directly. **Tab** moves to the next cell and adds a row at the end, **Enter** moves down a row, and **Esc** leaves the table. The **+** buttons along its edges add a row or a column. Right-click a cell to **Add row above** or **below**, **Add column left** or **right**, or delete a row, a column or the whole table. Click below a table to keep writing after it.

## Images and links

Paste an image, drag one in from your files, or choose `/image` to pick one. Images are kept with your notes, so a backup includes them.

Web addresses in a note become links you can click. Select some words and paste an address over them to link those words instead.

## Find and replace

**⌘F** (**Ctrl+F**) in an open note finds text in it, with **Replace** and **Replace all**.

## Reminders

Press the bell above a note to be reminded of it: **In an hour**, **This evening**, **Tomorrow morning**, or **Pick a day and time…** on the Bikram Sambat calendar. With the cursor on a line, say a checklist item, tick **Only this line** and the reminder is about just that line. When the time comes you get a reminder, like a day plan's; on a reminder card, **Open** takes you to the note.

A note's reminders show under its bar, each with **×** to remove it, and a bell marks the note in the list. A note in the Trash stays quiet.

## Tags

Write `#` and a word, like `#office` or `#ideas`, anywhere in a note to tag it. The tags you use show as a row under the folders; click one to see only the notes that carry it, and click it again to see them all.

## Save as Markdown

From **More** in an open note, **Save as Markdown…** saves the note as a `.md` file that opens in any text editor, with its pictures in a folder beside it. **Export all notes…** writes every note into a folder you choose, one folder of files for each notes folder.

## Star and tidy up

The **star** beside the bell keeps a note at the top of the list, in a **Starred** group. Drag starred notes up and down to put them in the order you want; everything else stays newest first. From **More** in an open note you can **Move to** another folder, **Copy as text** to paste into a message, **Move ticked items down** or **Remove ticked items** from a checklist, or **Move to Trash**.

## Folders

Notes start with three folders: **Daily**, **Office** and **Personal**. The chips along the top of the list switch between them, and **All** shows every note. Add your own with **New folder**, or rename and delete folders.

To file a note, drag it onto a folder. To throw it away, drag it onto **Trash**. Either way it says where the note went, with **Undo** if you change your mind. A filed note keeps its place in the list instead of jumping to the top.

## The Notes window

For longer writing, open Notes in a full window: the expand button beside an open note (**Open in window**), or the one above the list (**Open Notes in a window**). Folders run down the side, with the list and the note you're writing next to them. Add a folder with the **New folder** button beside **Folders**, and right-click a folder (or use its **⋯**) to **Rename** or **Delete folder**. Drag notes onto the folders and **Trash** there too.

In the window, **⌘K** (**Ctrl+K** on Windows and Linux) searches and **⌘N** (**Ctrl+N**) starts a **New note**.

A note open in more than one place, say the menu bar popover, the window and a sticky, stays the same in all of them as you type.

## Sticky notes

Put a note on your desktop: in an open note, choose **More › Stick to desktop**. It becomes a small sticky you can type into. From the sticky itself you can **Change colour**, **Keep above other windows**, **Fold** it down to its title, or drag a corner to **Resize** it. Its **×** (**Take off desktop**) removes the sticky; the note stays in Notes.

Stickies come back where you left them after a restart. Right-click the tray icon for **Hide sticky notes** or **Show sticky notes**, to put them all away or bring them all back at once.

## Type Nepali in English letters

Turn on **Type Nepali in English letters** (the **ने** button) and type as you would say it: `mero naam` becomes **मेरो नाम** as you type. It's the same typing as the [Nepali typing tool](/docs/tools).

## Search

The search button finds notes by their title or text. If nothing matches, it offers to make a **New note** with what you typed.

## Trash

A deleted note goes to the **Trash** and stays there for **30 days**, then goes for good. Open the Trash to **Put back** a note, **Delete now**, or **Empty Trash**.

Don't need Notes? Right-click its tab and choose **Hide**, or use **Arrange tabs…** in Settings.
