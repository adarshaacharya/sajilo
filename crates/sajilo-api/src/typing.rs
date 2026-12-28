//! What the Nepali typing tool draws.

dto! {
    /// A stretch of the text as read: a word that was typed, which can be
    /// changed to another spelling, or what stands between words.
    pub struct TypingPiece {
        pub text: String,
        /// The word as typed in English letters; null between words.
        pub typed: Option<String>,
        /// Which word of the text it is, to choose another spelling for it.
        pub key: Option<String>,
    }
}
