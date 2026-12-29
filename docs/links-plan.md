# Links: save a copied link — plan

Status: approved, being built on `feat/links` (from `main` at e254e25). Two
steps: save and show, then folders inside Links.

## Why

People find a link (a flat for rent, a form, a paper, a video) and have nowhere
quick to keep it. Browser bookmarks are tied to one browser and most people
never open them again. Sajilo is already open in the tray all day, so it can be
the one place: copy the link, one click, done.

Most users are on Windows and are not technical. So: few things on screen,
nothing to set up, nothing to learn.

## What the user does

1. Copies a link in any app.
2. Right-clicks the Sajilo tray icon and picks **Save copied link**.
3. The link is saved at once, and the **save card** slides in saying **Saved to
   Links**, with one box for a few words ("flat for rent, Baneshwor"). Words
   are optional. Closing the card any way keeps them; Undo takes the link back.
4. The link is on the **Links** page, under More. Clicking it opens the website.

Three ways in today, and a fourth to come:

| Where | Systems | How |
|---|---|---|
| Copying a link in any app | Windows, macOS | a card offers to save it; off unless switched on, and nothing is saved without Save |
| Tray menu, "Save copied link" | Windows, macOS | reads the clipboard once, on the click, and opens the card |
| Links page, "Save copied link" button | all three | reads it once, and shows the saved link in the list |
| A shortcut of its own, off until keys are chosen | all three | the same as the tray menu; comes later, see below |

## Decisions, and the reason for each

### 1. Links is a page of its own, under More

Links has its own page from the first version: a `/links` tab with a link icon
that sits under More by default (never added to the default tab bar; like any
tab, the user can drag it there).

- The page has a bar at the top (a box to paste a link into, with the "Save
  copied link" button in it), the folder row and the list. A link dragged onto
  a folder moves there.
- Links and their folders do not appear in the Notes screen or the Notes
  window. Notes search still finds them, and a result that is a link opens the
  site.
- It is a module like the others (`linksEnabled`, on by default), so it can be
  switched off in Settings › Customize. While it is off, the tray item is
  greyed out.

Storage is unchanged by this: links are still ordinary notes (decisions 6 and
7), so search, reminders, Trash, export and backup work with no new code.

What follows from having a page of its own:

- **Edit is a small form in the list**, in place of the link's row: its name
  and its address, with Save and Cancel. The first build opened the note's
  editor instead, which showed the address as a chip and read as the wrong
  screen for "Edit".
- **"Open as note" opens the note's editor inside the Links page**, the same
  editor Notes uses, for more lines about a link or a reminder on it.
- **A reminder set on a link opens the Links page**, not Notes.
- **Trashed links are in Notes › Trash**, with every other trashed note. The
  Links page has no Trash of its own in this version; "Move to Trash" shows
  Undo, and saving the same address again brings it back.
- **Checklist items in a link's words stay out of Notes › Tasks**, because
  Tasks opens its notes in Notes.

### 2. The names: "Links" and "Save copied link"

- "Links" is the word the user just clicked: browsers, Facebook and YouTube all
  say "Copy link". The chain reads copy link → save copied link → Links.
- "Bookmarks" is a browser word. Mozilla's own research found 73% of people
  knew the Bookmarks menu and 36% used it. It also suggests importing and
  syncing browser bookmarks, which this doesn't do.
- "Saved" is what Facebook and Instagram use, but it names no kind of thing.
- "Save to Sajilo" is right only for a button that lives outside Sajilo: the
  browser extension planned for the next version.
- Nepali: लिङ्क. It is the word people say, and `ne.json` already uses spoken
  loanwords where people use them (नोट, फोल्डरहरू, ट्र्यास).

Every word inside the app is in `en.json` and `ne.json`. The tray item is
English, like every other item in that menu today.

| English | Nepali |
|---|---|
| Links | लिङ्क |
| Save copied link | कपी गरेको लिङ्क सेभ गर्नुहोस् |
| Saved to Links | लिङ्कमा सेभ भयो |
| Copy a link first, or paste it here | पहिले लिङ्क कपी गर्नुहोस्, वा यहाँ पेस्ट गर्नुहोस् |

### 3. Save first, words after, with Undo

The menu item says "Save", so it saves. The card that follows is a receipt with
an optional words box, a folder, a reminder and Undo. Ignored, it leaves after
about 8 seconds; closing it any way loses nothing.

### 4. A copied link is offered, never saved by itself

Changed at the owner's request; the first plan never noticed a copied link.
Copying a link in any app brings up the card with the address and **Save**. It
is off by default, with the same switch on the Links page and in Settings ›
System › Privacy.

- It asks rather than saves: otherwise every link anyone copied would end up in
  their list. Left alone for 6 seconds it goes, and nothing is kept.
- Nobody asked for this card, so it never takes the keyboard and never pushes a
  break or reminder card aside. With one of those on screen it isn't shown.
- A link already on the Links page isn't offered again.
- It opens beside the pointer, where the link was just copied, on whichever
  screen that is, and flips to the other side near an edge. It doesn't use or
  change the spot the other cards remember.
- Pressing Save turns the same card into the saved one, where it stands, cursor
  in the words box.
- Not on Linux: Wayland gives an app in the background no dependable way to see
  a copy, so no switch is shown there.

The cost is that Sajilo checks what is copied. What it looks at, and what it
doesn't, is under Privacy.

### 5. The quick note is only for notes

Its shortcut does not read the clipboard: a link copied an hour ago would be
sitting in it, and "buy milk" + Enter would be saved as that link's words. The
save card has a shortcut of its own instead.

### 6. One built-in folder with a fixed id, no schema change

`note_folders.role` has `CHECK (role IN ('user', 'daily'))`, which SQLite can't
widen without rebuilding a table other tables reference. So:

- The folder has the fixed id `links`. Every other id is a random UUID. Its
  `role` stays `user` in the database; the API reports it as `links`.
- There is no pointer in settings to drift out of step.
- It is made whenever Notes is made ready: at startup, and again after a backup
  is restored (a backup taken before this version has no such folder).
- Rename and delete are refused in Rust for this id.
- **Its stored name never gets in the user's way.** The name shown comes from
  i18n; the stored one only appears in an export. It takes "Links" when that is
  free, otherwise "Saved links", then "Saved links 2", and so on. If the user
  later creates a folder called "Links", or renames one to it, the built-in
  folder gives the name up and takes the next free one. A user's own "Links"
  folder is never adopted, so its notes stay in All.

### 7. A saved link is an ordinary note

Body: the words on the first line, then the address alone on its own line. With
no words, just the address. The note body stays the only source of truth.

"Is this a link?" has one answer everywhere: a note in the Links folder (or a
folder inside it) whose body has a line that is only an http(s) address.

Saving an address that is already there:

- It moves to the top and stays in the folder it is in, unless the user picks
  another.
- The card shows its existing words in the box, ready to edit.
- Saving with no new words keeps the old ones.
- Changing the words changes that one line and nothing else in the note.
- One that is in the Trash is brought back rather than a second made.

### 8. Folders inside Links (step 2)

People want "Research papers" and "YouTube" inside Links, as with browser
bookmark folders.

- The schema already allows it: `note_folders.parent_id` exists "for nested
  folders later", and names are already unique per parent. A folder inside
  Links has `parent_id = 'links'`. No schema change.
- Folders rather than `#tags`: names can have spaces and be renamed, and it is
  how bookmarks work in every browser.
- One level only.
- They reuse what folders already do: the name box, rename, delete only when
  empty, and dragging a row onto a folder to move it.
- A link saved without picking a folder sits in Links itself.

### 9. `arboard` for the clipboard, used directly

`tauri-plugin-clipboard-manager` is a thin wrapper over `arboard` that also
registers seven web commands. Using `arboard` directly registers none.

```toml
arboard = { version = "3.7", default-features = false, features = ["wayland-data-control"] }
```

- Read on a worker thread; a main-thread read can freeze the app on Linux.
- Any failure is treated as "nothing copied": the card opens and says "Copy a
  link first, or paste it here".

### 10. Saving is separate from the clipboard and the window

A browser extension with "Save to Sajilo" on a link's right-click menu is
planned for the next version. So the layers are kept apart:

| Layer | Where | Knows about |
|---|---|---|
| Is this text a web address? | `sajilo-core::notes::link` | nothing but the text |
| Save a link | `crate::notes::save_link` | the database only |
| Read the clipboard | `commands/links.rs` | the clipboard only |
| Show the result | `commands/link_card.rs` | the card only |

The extension will call the second layer through its own door.

## What the code review found

- **Titles and previews both damage addresses.** `plain_line` removes
  `_ * ~ =` and backticks from every title and preview; `=` is in every `?v=`
  link. Previews are also cut at 120 characters. So Rust reads the address from
  the body and sends it in a new `link` field.
- **The same bug affects normal notes today.** `plain_line` now passes web
  addresses through whole.
- **Notes is made ready once per run** (a `READY` flag), so a restored backup
  is not looked at again until restart. Restoring now clears the flag.
- **Clicking a row opens the site**, so rows get a visible ⋯ button.
- **Note bodies are Unicode-normalised (NFC) on save.** "Exactly as copied"
  holds for percent-encoded addresses, which is what browsers copy.

## How it works

### Storing

- `limits::LINK = 2000`. A longer address is refused with a message, never cut.
  Words are cut to `limits::TITLE` (120).
- Only `http` and `https`, parsed with the `url` crate, with a host. The text
  must be one address and nothing else after trimming.

### Commands

| Command | Does |
|---|---|
| `links_save_copied` | reads the clipboard in Rust, checks it, saves; returns the note id, address, words, folder, and whether it was new |
| `links_save(address, words, folder)` | checks and saves a given address; also how words and folder are changed after a save |
| `links_edit(id, address, words)` | Edit on the page: changes a saved link's address, its words, or both; refuses an address another link already has |
| `links_list` | the folders inside Links and every saved link, for the page |
| `link_card` | what the open card is about |
| `link_card_save(text)` | saves the link on offer, or one pasted into a card that had none |
| `link_offer_enabled`, `set_link_offer_enabled` | the switch in Settings |
| `link_card_words(id, words)` | the words typed so far, held in Rust until the card closes |
| `link_card_move`, `link_card_new_folder`, `link_card_remind`, `link_card_undo`, `link_card_put_back`, `link_card_close` | the card's controls |

Undo moves the link to the Trash and "Put back" restores it, so a link that had
come back from the Trash returns there.

### The save card

The same window as the break and reminder cards (`system/card_window.rs`): 380
wide, bottom centre on Windows, top centre on macOS and Linux, opening where it
was last dragged.

```
┌──────────────────────────────────────────┐
│ [f]✓  Saved to Links                   ✕ │
│       facebook.com/groups/…              │
│ [ Add a few words to find it later     ] │
│ 🗀 Links ⌄  🔔 Remind me   Undo  [Done] │
└──────────────────────────────────────────┘
```

- **It takes the keyboard**, unlike the other cards, because the user asked for
  it, and hands it back to the previous app on closing.
- **It doesn't wait behind a reminder.** A break or reminder card on screen
  makes room; what it was about is still waiting, so it comes back when the
  save card closes. One that falls due meanwhile waits too.
- **What it holds lives in Rust**, so typed words are kept whichever way the
  window goes: Enter, Esc, Done, the close button, its time running out, the
  system closing it, another link saved, or Sajilo quitting.
- It closes by itself after 8 seconds, but not while the mouse is on it, a list
  is open, or anything was typed or changed.
- Lists open inside the card. "This evening" is left out once 6 PM has passed.
- A paste box takes more than 2,000 characters, so a longer address arrives
  whole and is refused rather than cut to one that fits.

### The Links page

```
[ Paste a link            Save copied link ]
[All 4] [Research papers 2] [YouTube 1] [+]

STARRED
★ Loksewa syllabus                                    ↗
  🔗 psc.gov.np/syllabus/…
TODAY
  Flat for rent, Baneshwor                       ⋯    ↗
  f Facebook · groups  🔔
  GitHub · tauri-apps/tauri                           ↗
  github.com
```

- Line one is the user's words; line two is the site's mark and name from
  `linkLabel()`. With no words, line one is the `linkLabel()` text for a
  site it knows, and the whole address (without its `https://`) for any other.
- Click opens the site through `open_external_url`. The ⋯ button and a
  right-click give: Open link, Edit, Copy link, Star, Move to folder, Open as
  note, Move to Trash.
- Right after "Save copied link", a line for a few words opens under the new
  row, with Undo.
- With no words, line two is the address without its `https://`, unless line
  one already is.

### Privacy, not optional

- The website is never contacted: no page title, picture or icon. Marks for
  well-known sites ship with the app; any other site gets a plain link glyph.
- The clipboard is read on "Save copied link", and, while the switch is on, when
  something that may be a link is copied (`commands::link_watch`):
  - twice a second the system is asked for the clipboard's change number, which
    is a counter and not its contents
  - when it moves, macOS 15.4 and later is asked whether it looks like a web
    link, and only after a yes is it read. Older macOS and Windows have no such
    question, so the text is read, checked and dropped if it isn't a link
  - what a password manager marks as secret is not looked at, nor anything
    copied inside Sajilo. A password copied from an ordinary note has no such
    mark, and where the text has to be read it is read and dropped
  - macOS may one day warn when an app reads the clipboard by itself; the
    switch is there for that too
- What is copied is never stored or logged; a link on offer is held in memory
  while its card is up. The web layer gets no clipboard access.
- Usage counts gain `screen.links`, `action.link-save` and `action.link-open`.
  Never the address, the site or the words.

### Safety: a copied link is untrusted

- Only http and https are saved or opened, checked in Rust both times. A
  `javascript:`, `data:` or `file:` address is refused.
- An address with a hidden character in it (control, zero-width, or one that
  flips the writing direction) is refused. In the list, a name before an `@`
  is left out, so `https://bank.com@example.net/` reads as `example.net`.
- Addresses and words are only ever shown as text, never as markup, and reach
  the database as parameters, never as part of a query.
- The web layer is never handed the clipboard, only a checked web address, saved
  or on offer.
- Not protected against: a real site that is itself harmful. Opening a saved
  link opens it in the browser, as any link does.

## Tests

Rust, reading no network:

- saving with words and without
- an address with `_`, `~`, `#` and `=` comes back unchanged
- over 2,000 characters is refused, not cut
- `ftp:`, `file:`, `javascript:` and plain text are refused
- the same link twice: one note, at the top, in its folder, old words kept
  when none are given, new words replacing only that line
- Trash, restore, and saving a link that is in the Trash
- a user who already has a folder called "Links": theirs is untouched
- creating, or renaming to, the built-in folder's stored name works
- the Links folder can't be renamed or deleted
- a restored backup without the folder gets one; one with links keeps them
- links stay out of Tasks; search finds them
- `plain_line` keeps a web address whole
- a folder inside Links: create, move a link in, delete refused while it holds
  links; an export puts it inside the Links directory
- editing a link: its address or words change and no other line; a duplicate,
  a non-web address and a too-long one are refused
- the save card: an offered link saved only on Save, Undo of a new link and of one back from the Trash, the same
  link saved again, moving folder, words kept on closing, a clipboard with
  nothing, plain text or a very long link, and its reminder
- where a card goes when it grows for a list and shrinks again

## The shortcut comes later

Today the shortcut handler always opens the quick note and changing the keys
unregisters everything, so there is room for one shortcut. Once each target has
an entry of its own, "Save copied link" is one more that calls
`link_card::save_copied`.

## Not verified

- **The tray item end to end, on any system.** The dev build is not an app
  bundle, so nothing could click its tray menu for me. The pieces under it
  are tested; the click itself is not.
- **Windows:** the tray menu, focus arriving in the card after a menu click and
  going back afterwards, the clipboard-busy case.
- **Linux:** Wayland. Sajilo forces X11 there, so reads go through XWayland.
  There is no tray item there, so the card needs the shortcut.
- **macOS:** Apple has an API (15.4 and later) that warns when an app reads the
  clipboard without a paste; reported as still off by default.

## Not in this version

Browser extension, `sajilo://` links, drag and drop from a browser, importing
browser bookmarks, folders inside folders, sorting links into folders
automatically, page titles, sync, translating the tray menu, a Trash and a
search box on the Links page itself.
