//! What the assistant window and the shell say to each other.
//!
//! What a request comes to is one of two things, and the types keep them
//! apart: an [`AssistantLook`] only shows something, an [`AssistantChange`]
//! would save or alter something and waits for the user's yes. There is no
//! third kind, so a new action can't be added without saying which it is.

use sajilo_core::NepaliDate;
use sajilo_core::plan_move::MovedDay;
use sajilo_core::planner::{PlanTime, Recurrence};

dto_enum! {
    /// A bill Sajilo looks up for itself.
    pub enum AssistantBill {
        Electricity,
        Internet,
    }
}

dto! {
    /// What this build's assistant can do. Absent altogether when there is no
    /// assistant, and then nothing in Sajilo mentions one.
    pub struct AssistantInfo {
        /// It can take a request by voice, not only typed.
        pub hears: bool,
        /// A stand-in that knows a few fixed sentences, for trying the window
        /// without a model. Never in a released build.
        pub stand_in: bool,
    }

    /// A plan as it was understood. Nothing is saved until the user says so.
    pub struct AssistantPlan {
        pub title: String,
        /// The day named, or today when none was.
        pub date: NepaliDate,
        pub time: Option<PlanTime>,
        pub recurrence: Recurrence,
        /// Minutes before the time.
        pub reminder: Option<u32>,
    }

    /// A saved plan that was asked to be moved, and the days that can mean.
    pub struct AssistantMove {
        pub id: String,
        pub title: String,
        pub time: Option<PlanTime>,
        /// The day it is on now.
        pub date: NepaliDate,
        /// One day, or two where the words can be read both ways. Never none.
        pub days: Vec<MovedDay>,
    }

    /// Something to show. Never touches what the user has saved.
    #[serde(tag = "kind")]
    pub enum AssistantLook {
        /// The time now in a place, by its English name.
        WorldTime { place: String },
        /// A day in both calendars.
        Day { date: NepaliDate },
        /// When a festival falls, by its name in either script.
        Festival { name: String },
        /// The user's own bill; `None` when it wasn't said which.
        Bill { bill: Option<AssistantBill> },
        /// Opens one of the app's screens, by its route.
        OpenScreen { route: String },
    }

    /// Something that would change what the user has saved: shown on a card
    /// first, and done only by an [`AssistantYes`].
    #[serde(tag = "kind")]
    pub enum AssistantChange {
        SavePlan { plan: AssistantPlan },
        MovePlan { moving: AssistantMove },
    }

    /// One thing the assistant can do with a request.
    #[serde(tag = "kind")]
    pub enum AssistantAction {
        Look { look: AssistantLook },
        Change { change: AssistantChange },
    }

    /// What a request came to.
    #[serde(tag = "kind")]
    pub enum AssistantReply {
        Act { action: AssistantAction },
        /// More than one thing fits; the user picks.
        Unsure { choices: Vec<AssistantAction> },
        /// There is no such plan to change.
        NoPlan { title: String },
        /// Nothing fits.
        Unclear,
    }

    /// The user's yes to an [`AssistantChange`] they were shown, with whatever
    /// they put right on the card.
    #[serde(tag = "kind")]
    pub enum AssistantYes {
        SavePlan { plan: AssistantPlan },
        MovePlan { id: String, date: NepaliDate },
    }

    /// How a spoken request ended.
    #[serde(tag = "kind")]
    pub enum AssistantHeard {
        Words { text: String },
        /// Nobody spoke, or nothing could be made out.
        Nothing,
        /// The window closed, or typing began, before it ended.
        Cancelled,
    }
}
