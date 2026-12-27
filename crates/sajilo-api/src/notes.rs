//! Notes, as the Notes tab reads them. Ids are permanent: renaming or moving a
//! note or folder never changes one. Times are RFC 3339, UTC.

dto! {
    /// A folder, with how many notes (not in the Trash) it holds.
    pub struct NoteFolder {
        pub id: String,
        pub name: String,
        /// `daily` for the folder the day's notes go in, `user` otherwise.
        pub role: String,
        pub count: u32,
    }

    /// A note as the list shows it.
    pub struct NoteSummary {
        pub id: String,
        pub folder_id: String,
        /// The first line, plain. Empty for a note with nothing in it yet.
        pub title: String,
        pub preview: String,
        pub tags: Vec<String>,
        pub open_tasks: u32,
        pub done_tasks: u32,
        pub pinned: bool,
        pub created_at: String,
        pub updated_at: String,
        /// Which heading the list files it under (`today`, `yesterday`,
        /// `week`, or `2083-05` for a BS month), and that heading's words.
        pub group: String,
        pub group_label: String,
        /// When its next reminder goes off (RFC 3339), if it has one.
        pub next_reminder: Option<String>,
    }

    /// Everything the Notes tab's list needs, newest first, pinned on top.
    pub struct NotesList {
        pub folders: Vec<NoteFolder>,
        pub notes: Vec<NoteSummary>,
        /// How many notes are in the Trash.
        pub trash_count: u32,
    }

    /// A note in the Trash, most recently deleted first.
    pub struct NoteTrashed {
        pub id: String,
        pub title: String,
        pub preview: String,
        pub deleted_at: String,
        /// Days until it's deleted for good.
        pub days_left: u32,
    }

    /// One note, to edit.
    pub struct NoteDocument {
        pub id: String,
        pub folder_id: String,
        /// The note itself, in Markdown.
        pub body: String,
        /// Goes up with every save; a save must name the revision it edited.
        pub revision: u32,
        /// Where the cursor was, in characters from the start.
        pub cursor: Option<u32>,
        /// Notes that link here with `[[this note]]`.
        pub linked_from: Vec<NoteBacklink>,
        /// Its reminders still to come, soonest first.
        pub reminders: Vec<NoteReminder>,
    }

    /// A time Sajilo reminds you of a note, or of one line in it.
    pub struct NoteReminder {
        pub id: String,
        pub note_id: String,
        /// The line it's about, plain; none for the whole note.
        pub line: Option<String>,
        /// When it goes off, RFC 3339, UTC.
        pub fire_at: String,
        /// Its day in Nepal: `today`, `tomorrow`, or `later` with the date
        /// written out in `date_label` (`Push 5, 2083`, or in Nepali).
        pub day: String,
        pub date_label: String,
        /// Its time in Nepal, for the clock the user chose.
        pub hour: u32,
        pub minute: u32,
    }

    pub struct NoteBacklink {
        pub id: String,
        pub title: String,
        /// The line that holds the link, plain.
        pub line: String,
    }

    /// What a save changed.
    pub struct NoteSaved {
        pub id: String,
        pub revision: u32,
        pub title: String,
    }

    /// An open checklist item from any note, as the Tasks list shows it.
    /// The note's text is the item's one copy: this is read from it.
    pub struct NoteTask {
        pub note_id: String,
        pub note_title: String,
        pub folder_id: String,
        /// Its line in the note, from 0: what ticking it names, with `text`.
        pub line: u32,
        /// The item's words, plain, without its `@date`.
        pub text: String,
        /// When it's due, `YYYY-MM-DD` in Nepal, if its line says.
        pub due: Option<String>,
        /// That day as the list writes it: `Poush 8`, with the weekday for a
        /// day in the coming week (`Wed, Poush 8`); empty with no date.
        pub due_label: String,
        /// Which heading it goes under (`overdue`, `today`, `tomorrow`,
        /// `week`, `later` or `none`), and that heading's words.
        pub group: String,
        pub group_label: String,
    }

    /// A search result, with the words that matched marked.
    pub struct NoteSearchHit {
        pub id: String,
        pub folder_id: String,
        pub title: Vec<NoteTextPart>,
        pub snippet: Vec<NoteTextPart>,
        /// For a saved link, its web address: picking the result opens the
        /// site rather than a note.
        pub link: Option<String>,
    }

    pub struct NoteTextPart {
        pub text: String,
        pub hit: bool,
    }

    /// Sent to every window when a note changes, so the popover, the Notes
    /// window and a sticky all show the same text. `id` is the note's, or
    /// none for a change to folders or the Trash; `revision` is the note's
    /// revision now, or none once it's in the Trash or gone.
    pub struct NoteChanged {
        pub id: Option<String>,
        pub revision: Option<u32>,
    }

    /// A note stuck to the desktop.
    pub struct NoteSticky {
        pub note_id: String,
        /// Kept above other windows.
        pub on_top: bool,
        /// Folded down to its title bar.
        pub collapsed: bool,
        /// The strip along its top: `gold`, `green`, `violet`, `blue` or
        /// `coral`.
        pub color: String,
    }

    /// An image kept for a note: what `![](sajilo-image:<id>)` points at.
    pub struct NoteImage {
        pub id: String,
        pub width: u32,
        pub height: u32,
    }

    /// The quick note's shortcut, for Settings.
    pub struct QuickNoteShortcut {
        /// The keys, joined by `+` with modifiers first (`Control+Alt+KeyN`),
        /// as recorded in Settings; or `off`.
        pub current: String,
        /// Whether it's actually listening: false when another app holds the
        /// same keys.
        pub working: bool,
        /// A Wayland session, where an app can't listen for keys over other
        /// apps: the shortcut belongs in the desktop's own settings there.
        pub wayland: bool,
    }
}
