//! Saved links, as the Links page reads them. A link is a note whose text is
//! a few words and one web address, kept in the Links folder or a folder
//! inside it; see `sajilo_core::notes::link`.

use crate::notes::{NoteFolder, NoteReminder};

dto_enum! {
    /// What the save card has to say.
    pub enum LinkCardState {
        /// A link was just copied; nothing is saved unless Save is pressed.
        Offered,
        Saved,
        /// The address was saved before, and is where it was.
        Already,
        /// Undo took it back.
        Removed,
        /// No text on the clipboard.
        Nothing,
        /// Text, but not one web address.
        NotWeb,
        TooLong,
        /// The link could not be written down.
        Failed,
    }
}

dto! {
    /// A saved link as the list shows it.
    pub struct LinkSummary {
        pub id: String,
        pub folder_id: String,
        /// The web address, as it was saved. None for a note here that no
        /// longer has one (its address was edited away): it lists and opens
        /// as a plain note.
        pub address: Option<String>,
        /// What the user wrote about it, plain. Empty with nothing written.
        pub words: String,
        pub pinned: bool,
        pub updated_at: String,
        /// Which heading the list files it under, and that heading's words;
        /// the same headings as Notes.
        pub group: String,
        pub group_label: String,
        /// When its next reminder goes off (RFC 3339), if it has one.
        pub next_reminder: Option<String>,
    }

    /// Everything the Links page needs, newest first, starred on top.
    pub struct LinksList {
        /// The Links folder itself: where a link saved to no folder goes.
        pub folder_id: String,
        /// The folders inside Links, with how many links each holds.
        pub folders: Vec<NoteFolder>,
        pub links: Vec<LinkSummary>,
    }

    /// What saving a link did.
    pub struct LinkSaved {
        pub id: String,
        pub address: String,
        /// Its words as written, to edit: what it already had when the
        /// address was saved before.
        pub words: String,
        pub folder_id: String,
        /// False when this address was already saved: that one was moved to
        /// the top (and out of the Trash) instead of a second being made.
        pub created: bool,
        /// It was in the Trash, and saving it took it back out.
        pub restored: bool,
    }

    /// What "Save copied link" on the Links page did.
    pub struct QuickLink {
        /// The link just saved; none when nothing copied could be saved.
        pub saved: Option<LinkSaved>,
        /// The copied text was a link, but one too long to save.
        pub too_long: bool,
    }

    /// One of the times "Remind me" offers on the save card.
    pub struct LinkCardTime {
        /// `hour`, `evening` or `tomorrow`.
        pub when: String,
        /// The time it means, in Nepal.
        pub hour: u32,
        pub minute: u32,
        /// The link's reminder is this one; picking it again takes it off.
        pub picked: bool,
    }

    /// The save card: the link just saved and what can be changed about it.
    pub struct LinkCardView {
        pub state: LinkCardState,
        /// The address on offer, while the state is `offered`.
        pub offered: Option<String>,
        /// None when nothing is saved.
        pub link: Option<LinkSaved>,
        /// The Links folder itself, whose name is the app's own word.
        pub root_id: String,
        /// The folders inside it.
        pub folders: Vec<NoteFolder>,
        /// The link's next reminder.
        pub reminder: Option<NoteReminder>,
        pub times: Vec<LinkCardTime>,
    }
}
