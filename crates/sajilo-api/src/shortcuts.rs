//! Shortcuts that work over any app, as Settings records and shows them.

dto_enum! {
    /// What a shortcut opens. Each has keys of its own.
    pub enum ShortcutTarget {
        QuickNote,
        Assistant,
    }
}

dto! {
    /// One shortcut, for Settings.
    pub struct GlobalShortcut {
        /// The keys, joined by `+` with modifiers first (`Control+Alt+KeyN`),
        /// as recorded in Settings; or `off`.
        pub current: String,
        /// Whether it's actually listening: false when another app holds the
        /// same keys.
        pub working: bool,
        /// A Wayland session, where an app can't listen for keys over other
        /// apps: the shortcut belongs in the desktop's own settings there.
        pub wayland: bool,
        /// Pressed often enough by now that it needn't be shown in passing.
        pub known: bool,
    }
}
