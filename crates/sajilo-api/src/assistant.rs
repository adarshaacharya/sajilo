//! What the assistant window and the shell say to each other.

use sajilo_core::NepaliDate;
use sajilo_core::planner::{PlanTime, Recurrence};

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

    /// One thing the assistant can do with a request.
    #[serde(tag = "kind")]
    pub enum AssistantAction {
        /// The time now in a place, by its English name.
        WorldTime { place: String },
        /// A day in both calendars.
        Day { date: NepaliDate },
        /// Opens one of the app's screens, by its route.
        OpenScreen { route: String },
        /// Asks before saving a plan.
        SavePlan { plan: AssistantPlan },
    }

    /// What a request came to.
    #[serde(tag = "kind")]
    pub enum AssistantReply {
        Act { action: AssistantAction },
        /// More than one thing fits; the user picks.
        Unsure { choices: Vec<AssistantAction> },
        /// Nothing fits.
        Unclear,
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
