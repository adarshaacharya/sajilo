//! What the assistant window and the shell say to each other.
//!
//! What a request comes to is one of three things, and the types keep them
//! apart: an [`AssistantLook`] only shows something, an [`AssistantDeed`] is
//! done at once and leaves nothing behind that a word doesn't end, and an
//! [`AssistantChange`] would save or alter something and waits for the user's
//! yes. A new action can't be added without saying which it is.

use sajilo_core::NepaliDate;
use sajilo_core::places::Place;
use sajilo_core::plan_move::MovedDay;
use sajilo_core::planner::{PlanTime, Recurrence};
use sajilo_core::tools::land::LandUnit;
use sajilo_core::tools::units::WeightUnit;
use sajilo_core::world_places::WorldPlace;

use crate::alerts::{AlertDirection, AlertItem};
use crate::bazar::{Fuel, Metal};
use crate::news::NewsSource;
use crate::rashifal::{RashiSign, RashifalPeriod};

dto_enum! {
    /// A bill Sajilo looks up for itself.
    pub enum AssistantBill {
        Electricity,
        Internet,
    }
}

dto_enum! {
    /// What an amount of gold or silver was given in.
    pub enum AssistantWeight {
        Tola,
        Gram,
    }
}

dto_enum! {
    /// The kinds of document the user can keep, by the names their page has
    /// for them. `Custom` is any other, called what the user calls it.
    pub enum AssistantDocument {
        Citizenship,
        Nid,
        Passport,
        DrivingLicence,
        Bluebook,
        Pan,
        Insurance,
        Warranty,
        Custom,
    }
}

dto_enum! {
    /// Something about Sajilo itself that a request can change, by what its
    /// own settings call it.
    pub enum AssistantSettingName {
        Theme,
        Language,
        Numerals,
        TextSize,
        Accent,
        Clock,
        HomePlace,
        /// The user's own sign.
        Rashi,
        WorkHours,
        QuietHours,
        EyeBreak,
        StandBreak,
        WaterBreak,
        WaterGoal,
        Breakfast,
        Lunch,
        Dinner,
        Bedtime,
        /// Every notification at once.
        Notifications,
        NotificationsPause,
        BreaksPause,
        HolidayReminder,
        FestivalReminder,
        IpoReminder,
        RashifalReminder,
        QuizReminder,
        /// The cards on Today, each its own.
        WeatherCard,
        NepseCard,
        GoldCard,
        SilverCard,
        ForexCard,
        ClocksCard,
    }

    /// A list the user pins things to.
    pub enum AssistantList {
        Shares,
        Stations,
        Vegetables,
        Places,
        Clocks,
        Currencies,
    }

    /// Where a tab is.
    pub enum AssistantTabPlace {
        Bar,
        More,
        Hidden,
    }
}

dto_enum! {
    /// What a stopwatch can be told.
    pub enum AssistantWatch {
        Start,
        Pause,
        Lap,
        Reset,
    }
}

dto_enum! {
    /// Something the assistant needs on this computer, downloaded once.
    #[derive(PartialOrd, Ord)]
    pub enum AssistantPart {
        /// Works out what was asked. The others are no use without it.
        Understands,
        /// Turns speech into words.
        Hears,
        ManVoice,
        WomanVoice,
    }

    /// A line of a plan on its card.
    #[derive(PartialOrd, Ord)]
    pub enum AssistantPlanPart {
        Day,
        Time,
        Repeat,
    }

    /// How the download is going.
    pub enum AssistantDownload {
        /// Nothing is on its way.
        Idle,
        Running,
        Paused,
        /// Waiting for the internet; it goes on by itself.
        Offline,
        /// It broke off for another reason and waits to be started again.
        Failed,
        /// Not begun: the disk has no room for what was asked.
        NoSpace,
        /// Not begun: the programs for it don't start on this computer, which
        /// is most likely too old for them.
        CantRun,
    }

    /// How a newer release of a part is getting here.
    pub enum AssistantUpdateStep {
        /// Large, or not wanted by itself: it waits for a press.
        Waits,
        /// Small, and waiting for internet that isn't limited.
        WaitsForInternet,
        /// The disk has no room for it.
        NoSpace,
        Running,
        /// It is here, and is being tried before it is used.
        Trying,
    }
}

dto! {
    /// What of the assistant is on this computer, and what is on its way.
    pub struct AssistantParts {
        /// The terms and privacy page has been agreed to.
        pub agreed: bool,
        pub have: Vec<AssistantPart>,
        /// Still to come, the one being downloaded first.
        pub queue: Vec<AssistantPart>,
        /// Whether everything is here: understanding, hearing and one voice.
        pub complete: bool,
        pub download: AssistantDownload,
        /// Of everything asked for together.
        pub percent: u8,
        /// Of the first in `queue`.
        pub part_percent: u8,
        /// The voice answers are spoken in, or will be.
        pub voice: AssistantPart,
        /// With `NoSpace`, how much has to be freed, in megabytes.
        pub short_mb: Option<u32>,
        /// With `NoSpace`, whether understanding alone would still fit.
        pub fits_typing: bool,
        /// What a download would bring, to be said before it is asked for.
        pub to_get: AssistantToGet,
        /// What the parts here take up, in megabytes.
        pub on_disk_mb: u32,
        /// Nothing of it is here, and nobody said no to it yet: Today may
        /// offer it.
        pub offer: bool,
        /// Nothing was asked of it yet, so it still has to be shown how.
        pub first: bool,
        /// Which release does the understanding, such as "1.1".
        pub version: Option<String>,
        /// A newer release of something that is here, until it is in use.
        pub update: Option<AssistantUpdate>,
        /// Small updates come by themselves.
        pub updates_itself: bool,
        /// Whether the English words of what was heard are shown in English
        /// letters. None where nothing here can do that.
        pub english_letters: Option<bool>,
    }

    /// What is still to be downloaded for each thing to ask for, in megabytes.
    /// None where there is nothing to download it from.
    pub struct AssistantToGet {
        /// Understanding alone: typed questions.
        pub typing: Option<u32>,
        /// With hearing, for questions asked aloud.
        pub speaking: Option<u32>,
        /// Whatever is missing, with a voice for the answers.
        pub everything: Option<u32>,
    }

    pub struct AssistantUpdate {
        pub step: AssistantUpdateStep,
        /// What is still to be downloaded, in megabytes.
        pub mb: u32,
        pub percent: u8,
        /// Today needn't mention it: it was put away there, or is on its way.
        pub hidden: bool,
    }

    /// What this build's assistant can do. Absent altogether when there is no
    /// assistant, and then nothing in Sajilo mentions one.
    pub struct AssistantInfo {
        /// What it needs is on this computer. Until then, asking leads to the
        /// download.
        pub ready: bool,
        /// It can take a request by voice, not only typed.
        pub hears: bool,
        /// It can say an answer aloud.
        pub speaks: bool,
        /// A stand-in that knows a few fixed sentences, for trying the window
        /// without a model. Never in a released build.
        pub stand_in: bool,
        /// Which build this is, where one made for trying out says so.
        pub build: Option<String>,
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

    /// A saved plan that was asked to be moved, and where to that can mean.
    pub struct AssistantMove {
        pub id: String,
        pub title: String,
        pub time: Option<PlanTime>,
        /// The day it is on now.
        pub date: NepaliDate,
        /// One, or more where the words can be read in several ways. Never
        /// none.
        pub days: Vec<MovedDay>,
    }

    /// A saved plan, as much of it as tells it from another.
    pub struct AssistantSaved {
        pub id: String,
        pub title: String,
        pub time: Option<PlanTime>,
        /// The day in question: for one that repeats, one of its days.
        pub date: NepaliDate,
        pub recurrence: Recurrence,
    }

    /// A note of the user's own.
    pub struct AssistantNote {
        pub id: String,
        pub title: String,
    }

    /// A bill the user is reminded of, to be marked as paid.
    pub struct AssistantDue {
        pub id: String,
        pub title: String,
        /// `None` for one with no day of its own.
        pub due: Option<NepaliDate>,
        /// When it is due again; `None` for one that doesn't come round.
        pub next: Option<NepaliDate>,
    }

    /// Someone whose documents the user keeps beside their own.
    pub struct AssistantPerson {
        pub id: String,
        pub name: String,
    }

    /// A number, code or password: one to be saved, or one that is.
    pub struct AssistantNumber {
        pub document: AssistantDocument,
        /// What it is the number of, in the user's words. Empty for a kind
        /// that has a name of its own.
        pub label: String,
        pub number: String,
        /// `None` for the user's own.
        pub person: Option<AssistantPerson>,
    }

    /// What a setting is set to.
    #[serde(tag = "kind")]
    pub enum AssistantValue {
        Switch { on: bool },
        /// One of a few, by the word it is saved as: `dark`, `himali`.
        Choice { choice: String },
        Hours { from: PlanTime, to: PlanTime },
        At { at: PlanTime },
        /// Water to drink in a day.
        Water { ml: u32 },
        Place { id: String, name: String, name_ne: String },
        Sign { sign: RashiSign },
    }

    /// A change to Sajilo itself, with how it is now beside it.
    #[serde(tag = "kind")]
    pub enum AssistantSetting {
        Set {
            name: AssistantSettingName,
            /// `None` while nothing was ever chosen.
            from: Option<AssistantValue>,
            to: AssistantValue,
        },
        /// A tab, by its route, put somewhere else.
        Tab {
            route: String,
            from: AssistantTabPlace,
            to: AssistantTabPlace,
            /// The tab that has to leave a full bar for it.
            pushed: Option<String>,
        },
        /// Something pinned to a list, or taken off it.
        Pin {
            list: AssistantList,
            /// What it is saved as: `NABIL`, `Asia/Tokyo`.
            id: String,
            name: String,
            pin: bool,
        },
    }

    /// Something to show. Never touches what the user has saved.
    #[serde(tag = "kind")]
    pub enum AssistantLook {
        /// The time now in a place, by its English name.
        WorldTime {
            /// As it was asked for.
            place: String,
            /// The places by that name: none when there is no clock for it.
            found: Vec<WorldPlace>,
        },
        /// A day in both calendars.
        Day { date: NepaliDate },
        /// When a festival falls, by its name in either script.
        Festival { name: String },
        /// The user's own bill; `None` when it wasn't said which.
        Bill { bill: Option<AssistantBill> },
        /// The NEPSE index now.
        Nepse,
        /// One company's share, by its symbol or name.
        Share { company: String },
        /// What so much gold or silver costs.
        Metal { metal: Metal, amount: f64, unit: AssistantWeight },
        Fuel { fuel: Fuel },
        /// What an amount of money comes to, from rupees or into them.
        Forex { currency: String, amount: f64, from_npr: bool },
        /// The weather now, or on a day.
        Weather {
            /// As it was asked for; `None` for the user's own place.
            asked: Option<String>,
            /// `None` with `asked`: no place by that name.
            place: Option<Place>,
            /// The day, when it wasn't for now.
            on: Option<NepaliDate>,
        },
        /// `None` for the user's own sign.
        Rashifal { sign: Option<RashiSign>, period: RashifalPeriod },
        /// The next public holiday.
        NextHoliday,
        /// The user's plans on a day, or the next ones.
        Plans { date: Option<NepaliDate> },
        /// The number of an office or service in the directory, or its site.
        /// `said` is the name with the word before it, where there was one:
        /// the model hears "hospital" in "Bir hospital".
        Contact { name: String, said: Option<String>, website: bool },
        /// The newest stories: of one newsroom, or about one thing.
        News { source: Option<NewsSource>, about: Option<String> },
        /// Numbers the user saved, covered until they press one.
        Numbers { found: Vec<AssistantNumber> },
        /// How much water was drunk today.
        Water,
        /// Sajilo is as it was asked to be, so there is nothing to change.
        Already {
            setting: AssistantSetting,
            /// Where it is set by hand.
            page: String,
        },
        /// An area in another unit.
        Land { value: f64, from: LandUnit, to: LandUnit, worth: f64 },
        /// A weight in another unit.
        Weight { value: f64, from: WeightUnit, to: WeightUnit, worth: f64 },
        /// A price with VAT added to it, or taken out of it.
        Vat { added: bool, base: f64, vat: f64, total: f64 },
        /// Simple interest, at a rate in percent a year.
        Interest { principal: f64, rate: f64, years: f64, interest: f64, total: f64 },
        /// One of the app's screens, by its route.
        OpenScreen {
            route: String,
            /// The screen itself was asked for, so it opens at once. Otherwise
            /// it only has what was asked, and the user is told so.
            asked: bool,
            /// Something was to be changed, which is done by hand there.
            to_change: bool,
        },
    }

    /// How loud the radio is to be.
    #[serde(tag = "kind")]
    pub enum AssistantVolume {
        Up,
        Down,
        Mute,
        Unmute,
        To { percent: u8 },
    }

    /// Something done at once. Nothing the user has saved is touched by it,
    /// and it is as quickly undone: stop the radio, pause the stopwatch.
    #[serde(tag = "kind")]
    pub enum AssistantDeed {
        /// A station, by what the directory calls it.
        PlayRadio { slug: String, name: String },
        StopRadio,
        RadioVolume { volume: AssistantVolume },
        /// `Reset` only where there is no time on it to lose.
        Stopwatch { action: AssistantWatch },
    }

    /// A price to be told of.
    pub struct AssistantAlert {
        pub item: AlertItem,
        /// The company, where it is a share.
        pub name: Option<String>,
        pub direction: AlertDirection,
        pub price: f64,
        /// Where it stands today, when that is known.
        pub now: Option<f64>,
    }

    /// Something that would change what the user has saved: shown on a card
    /// first, and done only by an [`AssistantYes`].
    #[serde(tag = "kind")]
    pub enum AssistantChange {
        SavePlan {
            plan: AssistantPlan,
            /// Lines that weren't said clearly, or couldn't be kept as said:
            /// the card asks for a look at them.
            check: Vec<AssistantPlanPart>,
        },
        MovePlan { moving: AssistantMove },
        /// Removes a plan altogether, every day of it when it repeats.
        RemovePlan { plan: AssistantSaved },
        /// Ticks a plan off on its day.
        TickPlan { plan: AssistantSaved },
        AddNote {
            text: String,
            /// Today's note when `None`.
            to: Option<AssistantNote>,
            /// The note that was named and isn't there.
            missing: Option<String>,
        },
        PayBill { bill: AssistantDue },
        /// Glasses of water drunk just now; below nothing, taken back.
        LogWater { glasses: i32, ml: u32 },
        SaveNumber {
            number: AssistantNumber,
            /// It isn't in the request as it stands here, or something beside
            /// it there was left out: the card asks for a look at it.
            check: bool,
        },
        ChangeSetting {
            setting: AssistantSetting,
            /// It has a time that isn't in the request as it stands here: the
            /// card asks for a look at it.
            check: bool,
        },
        SetPriceAlert {
            alert: AssistantAlert,
            /// The price isn't in the request as it stands here.
            check: bool,
        },
        /// The time and the laps on the stopwatch would be gone.
        ResetStopwatch,
    }

    /// One thing the assistant can do with a request.
    #[serde(tag = "kind")]
    pub enum AssistantAction {
        Look { look: AssistantLook },
        Do { deed: AssistantDeed },
        Change { change: AssistantChange },
    }

    /// What a request came to.
    #[serde(tag = "kind")]
    pub enum AssistantReply {
        Act {
            action: AssistantAction,
            /// The plan that was asked to be changed and isn't there, when
            /// this is what the request comes to without it.
            missing: Option<String>,
        },
        /// Several of one kind, answered together. Never a page.
        Together { looks: Vec<AssistantLook> },
        /// It wasn't made out, most often because it was misheard. This is
        /// the closest thing to it: answered, and called a guess, or offered
        /// where it is a page.
        Perhaps { look: AssistantLook },
        /// More than one thing fits; the user picks.
        Unsure { choices: Vec<AssistantAction> },
        /// There is no such plan to change.
        NoPlan { title: String },
        /// Different things in one request: one at a time, please.
        Several,
        /// What the assistant can do was asked.
        Help,
        /// Nothing fits.
        Unclear,
        /// Understood, or as good as: nothing here does that.
        Beyond,
    }

    /// The user's yes to an [`AssistantChange`] they were shown, with whatever
    /// they put right on the card.
    #[serde(tag = "kind")]
    pub enum AssistantYes {
        SavePlan { plan: AssistantPlan },
        /// One of the days and times on its card.
        MovePlan { id: String, date: NepaliDate, time: Option<PlanTime> },
        RemovePlan { id: String },
        TickPlan { id: String, date: NepaliDate },
        AddNote { text: String, to: Option<String> },
        PayBill { id: String },
        LogWater { glasses: i32 },
        SaveNumber {
            number: AssistantNumber,
            /// How long before it runs out to remind the user, once they add
            /// the day: what the page of documents begins with.
            remind_days: Vec<u32>,
        },
        ChangeSetting { setting: AssistantSetting },
        SetPriceAlert { alert: AssistantAlert },
        ResetStopwatch,
    }

    /// What the microphone does while a request is spoken.
    #[serde(tag = "kind")]
    pub enum AssistantMicrophone {
        /// The computer is asking the user whether Sajilo may listen.
        Asks,
        /// It hears. The first one says that it is open, which can wait for
        /// the user to allow it.
        Hears {
            /// 0 for a quiet room, 1 for a loud voice.
            loudness: f32,
            /// Whether anyone has spoken yet.
            voice: bool,
            /// How much of the pause that ends the request has gone by: 1 is
            /// the end.
            pause: f32,
        },
        /// The words so far, as far as it is sure of them.
        Words { text: String },
        /// It is closed, and the words are being worked out.
        Closed,
    }

    /// How a spoken request ended.
    #[serde(tag = "kind")]
    pub enum AssistantHeard {
        Words { text: String },
        /// Nobody spoke, or nothing could be made out.
        Nothing,
        /// The computer doesn't let Sajilo listen, because the user said so.
        Refused,
        /// The window closed, or typing began, before it ended.
        Cancelled,
    }
}
