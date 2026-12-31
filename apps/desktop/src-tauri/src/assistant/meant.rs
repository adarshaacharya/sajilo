//! From what an engine understood to what the window may show.
//!
//! A model can come back with a screen that doesn't exist, a 32nd of a month
//! or an empty title. Everything it says is checked here against Sajilo's own
//! data, and what doesn't hold is dropped, never guessed at.

use sajilo_api::alerts::AlertDirection;
use sajilo_api::assistant::{
    AssistantAction, AssistantBill, AssistantChange, AssistantDeed, AssistantDocument,
    AssistantDue, AssistantLook, AssistantMove, AssistantNote, AssistantNumber, AssistantPerson,
    AssistantPlan, AssistantPlanPart, AssistantReply, AssistantSaved, AssistantWatch,
};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::gregorian_date_from;
use sajilo_core::called::titled;
use sajilo_core::focus::WATER_STEP_ML;
use sajilo_core::limits::{NOTE, TITLE, clip};
use sajilo_core::plan_move::{Put, any_called, moved, plans_called};
use sajilo_core::planner::{DayPlan, Recurrence, Reminder, upcoming_plans};
use sajilo_core::world_places::places_called;

use super::deeds;
use super::numbers;
use super::own::{Found, Own, Wanted};

/// More than this to pick from is asked again rather than listed.
const MOST_CHOICES: usize = 4;
/// More glasses at once than this, or taken back, is a number misheard.
const MOST_GLASSES: std::ops::RangeInclusive<i32> = -4..=8;
/// How far ahead the next day of a repeating plan can be.
const A_YEAR: i64 = 366;

/// Every screen that can be opened by a request; the test below keeps it to
/// the app's own routes. A `?` after one picks a part of that screen.
const SCREENS: [&str; 22] = [
    "/",
    "/converter",
    "/day",
    "/events",
    "/weather",
    "/news",
    "/bazar",
    "/rashifal",
    "/radio",
    "/directory",
    "/tools",
    "/focus",
    "/notes",
    "/keeper",
    "/jobs",
    "/bills",
    "/games",
    "/links",
    "/more",
    "/settings",
    "/settings/assistant",
    "/settings/notifications",
];

/// What the user has saved that a request can be about.
#[derive(Clone, Copy, Default)]
pub struct Saved<'a> {
    pub plans: &'a [DayPlan],
    /// The notes with a name of their own, newest first.
    pub notes: &'a [AssistantNote],
    /// The bills that are still to be paid, the first due first.
    pub bills: &'a [SavedBill],
    /// The numbers kept with the user's documents.
    pub numbers: &'a [AssistantNumber],
    /// Whose documents are kept beside the user's own.
    pub people: &'a [AssistantPerson],
    /// How Sajilo itself is set. Without it nothing of that can be changed,
    /// and its page opens instead.
    pub own: Option<&'a Own>,
}

/// A bill the user has a reminder for.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedBill {
    /// What it is for, by its template: `electricity`, `rent`.
    pub service: String,
    pub due: AssistantDue,
}

/// What an engine made of a request, before any of it is checked.
#[derive(Debug, Clone, PartialEq)]
pub enum Understood {
    Act(Meant),
    /// Several of one kind, to answer together.
    Together(Vec<Meant>),
    /// A plan called `missing` was to be changed and isn't there. Leaving
    /// that aside, it is this.
    Instead {
        missing: String,
        meant: Meant,
    },
    /// It can't be made out, and this is the closest thing to it.
    Perhaps(Meant),
    /// More than one thing fits.
    Unsure(Vec<Meant>),
    /// Different things at once.
    Several,
    /// What can be asked was asked.
    Help,
    /// It can't be made out.
    Unclear,
    /// Nothing here does that.
    Beyond,
}

/// One thing a request can mean, in the engine's words.
#[derive(Debug, Clone, PartialEq)]
pub enum Meant {
    WorldTime {
        place: String,
    },
    Day {
        date: NepaliDate,
    },
    Festival {
        name: String,
    },
    Bill {
        bill: Option<AssistantBill>,
    },
    /// Something of Sajilo's own to look up, already checked.
    Shows(AssistantLook),
    OpenScreen {
        route: String,
        /// The screen itself was asked for; see [`AssistantLook::OpenScreen`].
        asked: bool,
    },
    /// Opens the day of a saved plan, where anything can be done with it, or
    /// all of them when none was named.
    SeePlan {
        title: Option<String>,
    },
    SavePlan {
        plan: AssistantPlan,
        /// Lines the user should look at twice.
        check: Vec<AssistantPlanPart>,
        /// Where a saved plan by this name would go, if it was that one the
        /// user meant: "dentist lai bholi 6 baje sara" is easily taken for a
        /// new one.
        or_put: Option<Put>,
    },
    MovePlan {
        title: String,
        put: Put,
    },
    RemovePlan {
        title: String,
        /// The day it is on, when that was said.
        on: Option<NepaliDate>,
    },
    TickPlan {
        title: String,
        on: Option<NepaliDate>,
    },
    AddNote {
        text: String,
        /// The note to add it to; today's when none was named.
        to: Option<String>,
    },
    PayBill {
        service: String,
        /// Which one, where there are several of a kind.
        title: Option<String>,
    },
    LogWater {
        glasses: i32,
    },
    SaveNumber {
        /// What it is the number of, in the user's words.
        label: String,
        number: String,
        /// See [`AssistantChange::SaveNumber`].
        check: bool,
    },
    /// Something about Sajilo itself.
    ChangeSetting {
        /// One, or what it could be of several.
        wanted: Vec<Wanted>,
        /// See [`AssistantChange::ChangeSetting`].
        check: bool,
        /// Where it is changed by hand, for what isn't found here.
        page: String,
    },
    /// Something done at once.
    Do(AssistantDeed),
    PlayRadio {
        /// `None` for whichever they like: the one pinned first.
        station: Option<String>,
        /// The request, which has to have the name of the station in it.
        said: String,
    },
    ResetStopwatch,
    PriceAlert {
        /// `gold`, `silver`, or a share.
        item: String,
        direction: AlertDirection,
        price: f64,
        /// See [`AssistantChange::SetPriceAlert`].
        check: bool,
    },
    /// The number of a document that was saved, or its page.
    SeeNumber {
        document: AssistantDocument,
        person: Option<String>,
        /// The request, which holds the name of one the user named.
        said: String,
    },
}

impl Meant {
    /// Whether it leaves everything as it is. Spelled out for each, so a new
    /// one doesn't build until someone has decided.
    pub fn only_shows(&self) -> bool {
        match self {
            Self::WorldTime { .. }
            | Self::Day { .. }
            | Self::Festival { .. }
            | Self::Bill { .. }
            | Self::Shows(_)
            | Self::OpenScreen { .. }
            | Self::SeePlan { .. }
            | Self::SeeNumber { .. } => true,
            Self::SavePlan { .. }
            | Self::MovePlan { .. }
            | Self::RemovePlan { .. }
            | Self::TickPlan { .. }
            | Self::AddNote { .. }
            | Self::PayBill { .. }
            | Self::LogWater { .. }
            | Self::SaveNumber { .. }
            | Self::ChangeSetting { .. }
            | Self::Do(_)
            | Self::PlayRadio { .. }
            | Self::ResetStopwatch
            | Self::PriceAlert { .. } => false,
        }
    }
}

/// Checks what was understood against what the user has saved and the calendar.
pub fn checked(understood: Understood, saved: Saved, today: NepaliDate) -> AssistantReply {
    let every = |meant: Vec<Meant>| -> Vec<AssistantAction> {
        meant
            .into_iter()
            .filter_map(|meant| check(meant, saved, today).ok())
            .flatten()
            .collect()
    };
    match understood {
        Understood::Act(meant) => match check(meant, saved, today) {
            Ok(actions) => reply(actions, None),
            Err(Refused::NoPlan(title)) => AssistantReply::NoPlan { title },
            Err(Refused::Senseless) => AssistantReply::Unclear,
        },
        Understood::Together(meant) => together(every(meant)),
        // A page says nothing of the plan, so that it isn't there has to be
        // said instead.
        Understood::Instead { missing, meant } => match check(meant, saved, today) {
            Ok(actions) if !actions.is_empty() && !actions.iter().any(is_page) => {
                reply(actions, Some(missing))
            }
            _ => AssistantReply::NoPlan { title: missing },
        },
        Understood::Perhaps(meant) => match check(meant, saved, today).as_deref() {
            Ok([AssistantAction::Look { look }]) => AssistantReply::Perhaps { look: look.clone() },
            _ => AssistantReply::Unclear,
        },
        Understood::Unsure(meant) => reply(every(meant), None),
        Understood::Several => AssistantReply::Several,
        Understood::Help => AssistantReply::Help,
        Understood::Unclear => AssistantReply::Unclear,
        Understood::Beyond => AssistantReply::Beyond,
    }
}

/// The page a look opens, if that is what it is.
#[cfg(test)]
pub fn route(look: &AssistantLook) -> Option<&str> {
    match look {
        AssistantLook::OpenScreen { route, .. } => Some(route),
        _ => None,
    }
}

const fn is_page(action: &AssistantAction) -> bool {
    matches!(
        action,
        AssistantAction::Look {
            look: AssistantLook::OpenScreen { .. }
        }
    )
}

fn reply(mut actions: Vec<AssistantAction>, missing: Option<String>) -> AssistantReply {
    match actions.len() {
        0 => AssistantReply::Unclear,
        1 => AssistantReply::Act {
            action: actions.remove(0),
            missing,
        },
        _ => {
            actions.truncate(MOST_CHOICES);
            AssistantReply::Unsure { choices: actions }
        }
    }
}

/// Answers one under the other. Two pages can't both be opened, so those are
/// offered to pick from; two of the same are one.
fn together(actions: Vec<AssistantAction>) -> AssistantReply {
    let mut all: Vec<AssistantAction> = Vec::new();
    for action in actions {
        if !all.contains(&action) {
            all.push(action);
        }
    }
    let looks: Vec<AssistantLook> = all
        .iter()
        .filter(|action| !is_page(action))
        .filter_map(|action| match action {
            AssistantAction::Look { look } => Some(look.clone()),
            AssistantAction::Do { .. } | AssistantAction::Change { .. } => None,
        })
        .collect();
    if looks.len() > 1 && looks.len() == all.len() {
        AssistantReply::Together { looks }
    } else {
        reply(all, None)
    }
}

enum Refused {
    /// It can't be done as said: a date, name or screen that doesn't exist.
    Senseless,
    NoPlan(String),
}

/// The actions one meaning comes to: more than one when several plans go by
/// the name.
fn check(meant: Meant, saved: Saved, today: NepaliDate) -> Result<Vec<AssistantAction>, Refused> {
    let Saved {
        plans,
        notes,
        bills,
        numbers: kept,
        people,
        own,
    } = saved;
    let look = |look| Ok(vec![AssistantAction::Look { look }]);
    match meant {
        Meant::WorldTime { place } => {
            let place = named(&place)?;
            let found = places_called(&place);
            look(AssistantLook::WorldTime { place, found })
        }
        Meant::Day { date } => {
            gregorian_date_from(date).map_err(|_| Refused::Senseless)?;
            look(AssistantLook::Day { date })
        }
        Meant::Festival { name } => look(AssistantLook::Festival {
            name: named(&name)?,
        }),
        Meant::Bill { bill } => look(AssistantLook::Bill { bill }),
        Meant::Shows(shown) => look(shown),
        Meant::OpenScreen { route, asked } => look(screen(route, asked)?),
        Meant::SeePlan { title: None } => look(change_on("/events".to_owned())),
        Meant::SeePlan { title: Some(title) } => look(see_plan(named(&title)?, plans, today)?),
        Meant::SavePlan {
            plan,
            check,
            or_put,
        } => {
            let plan = sound_plan(plan).ok_or(Refused::Senseless)?;
            Ok(save_plan(plan, check, or_put.as_ref(), plans, today))
        }
        Meant::MovePlan { title, put } => move_plan(named(&title)?, &put, plans, today),
        Meant::RemovePlan { title, on } => remove(named(&title)?, on, plans, today),
        Meant::TickPlan { title, on } => tick(named(&title)?, on, plans, today),
        Meant::AddNote { text, to } => add_note(&text, to, notes),
        Meant::PayBill { service, title } => Ok(pay(&service, title.as_deref(), bills)),
        Meant::LogWater { glasses } => {
            if glasses == 0 || !MOST_GLASSES.contains(&glasses) {
                return Err(Refused::Senseless);
            }
            Ok(vec![AssistantAction::Change {
                change: AssistantChange::LogWater {
                    glasses,
                    ml: glasses.unsigned_abs() * WATER_STEP_ML,
                },
            }])
        }
        Meant::SaveNumber {
            label,
            number,
            check,
        } => {
            let number =
                numbers::sound(numbers::named(&label, number, people)).ok_or(Refused::Senseless)?;
            Ok(vec![AssistantAction::Change {
                change: AssistantChange::SaveNumber { number, check },
            }])
        }
        Meant::ChangeSetting {
            wanted,
            check,
            page,
        } => Ok(change_setting(&wanted, check, page, own)),
        Meant::Do(deed) => Ok(vec![AssistantAction::Do { deed }]),
        Meant::PlayRadio { station, said } => Ok(deeds::play(own, station.as_deref(), &said)),
        Meant::ResetStopwatch => Ok(vec![if own.is_some_and(Own::has_timed) {
            AssistantAction::Change {
                change: AssistantChange::ResetStopwatch,
            }
        } else {
            AssistantAction::Do {
                deed: AssistantDeed::Stopwatch {
                    action: AssistantWatch::Reset,
                },
            }
        }]),
        Meant::PriceAlert {
            item,
            direction,
            price,
            check,
        } => Ok(deeds::alert(own, &item, direction, price, check)),
        Meant::SeeNumber {
            document,
            person,
            said,
        } => look(numbers::saved(document, person.as_deref(), &said, kept)),
    }
}

/// A card for the new plan, and one for each that is saved by that name and
/// still to come, to be put there instead.
fn save_plan(
    plan: AssistantPlan,
    check: Vec<AssistantPlanPart>,
    or_put: Option<&Put>,
    plans: &[DayPlan],
    today: NepaliDate,
) -> Vec<AssistantAction> {
    let saved = or_put.map(|put| {
        let coming = plans_called(plans, &plan.title)
            .into_iter()
            .filter(|plan| plan.date >= today);
        moves(coming, put, today)
    });
    let new = AssistantAction::Change {
        change: AssistantChange::SavePlan { plan, check },
    };
    std::iter::once(new)
        .chain(saved.into_iter().flatten())
        .collect()
}

/// A card for each plan by that name that can go there.
fn move_plan(
    title: String,
    put: &Put,
    plans: &[DayPlan],
    today: NepaliDate,
) -> Result<Vec<AssistantAction>, Refused> {
    let moves = moves(plans_called(plans, &title), put, today);
    if moves.is_empty() {
        // It repeats, is done, or is there already: no card can move it, and
        // its own page shows why.
        let look = see_plan(title, plans, today)?;
        return Ok(vec![AssistantAction::Look { look }]);
    }
    Ok(moves)
}

/// A card for each of `plans` that can go there.
fn moves<'a>(
    plans: impl IntoIterator<Item = &'a DayPlan>,
    put: &Put,
    today: NepaliDate,
) -> Vec<AssistantAction> {
    plans
        .into_iter()
        .filter_map(|plan| {
            let days = moved(plan, put, today);
            (!days.is_empty()).then(|| AssistantAction::Change {
                change: AssistantChange::MovePlan {
                    moving: AssistantMove {
                        id: plan.id.clone(),
                        title: plan.title.clone(),
                        time: plan.time,
                        date: plan.date,
                        days,
                    },
                },
            })
        })
        .collect()
}

fn screen(route: String, asked: bool) -> Result<AssistantLook, Refused> {
    let screen = route.split('?').next().unwrap_or_default();
    if !SCREENS.contains(&screen) {
        return Err(Refused::Senseless);
    }
    Ok(AssistantLook::OpenScreen {
        route,
        asked,
        to_change: false,
    })
}

/// A page where something is changed by hand.
const fn change_on(route: String) -> AssistantLook {
    AssistantLook::OpenScreen {
        route,
        asked: false,
        to_change: true,
    }
}

/// A card for each thing it can be; or that it is so already; or, where there
/// is no such thing here, the page with what there is.
fn change_setting(
    wanted: &[Wanted],
    check: bool,
    page: String,
    own: Option<&Own>,
) -> Vec<AssistantAction> {
    let found: Vec<Found> = own
        .into_iter()
        .flat_map(|own| wanted.iter().flat_map(|wanted| own.find(wanted)))
        .collect();
    let changes: Vec<AssistantAction> = found
        .iter()
        .filter_map(|found| match found {
            Found::Change(setting) => Some(AssistantAction::Change {
                change: AssistantChange::ChangeSetting {
                    setting: setting.clone(),
                    check,
                },
            }),
            Found::Already(_) => None,
        })
        .collect();
    if !changes.is_empty() {
        return changes;
    }
    let look = match found.into_iter().next() {
        Some(Found::Already(setting)) => AssistantLook::Already { setting, page },
        _ => AssistantLook::OpenScreen {
            route: page,
            asked: false,
            to_change: true,
        },
    };
    vec![AssistantAction::Look { look }]
}

/// The bills of that kind. Without a reminder for one there is nothing to
/// mark: what is owed for electricity and internet is looked up, so that is
/// shown, and the rest is on the page where a reminder can be made.
fn pay(service: &str, title: Option<&str>, bills: &[SavedBill]) -> Vec<AssistantAction> {
    let of_kind: Vec<&SavedBill> = bills
        .iter()
        .filter(|bill| bill.service == service)
        .collect();
    let named = title
        .map(|title| titled(&of_kind, |bill| &bill.due.title, title))
        .unwrap_or_default();
    let found = if named.is_empty() {
        of_kind
    } else {
        named.into_iter().copied().collect()
    };
    if !found.is_empty() {
        return found
            .into_iter()
            .map(|bill| AssistantAction::Change {
                change: AssistantChange::PayBill {
                    bill: bill.due.clone(),
                },
            })
            .collect();
    }
    let look = match service {
        "electricity" => AssistantLook::Bill {
            bill: Some(AssistantBill::Electricity),
        },
        "internet" => AssistantLook::Bill {
            bill: Some(AssistantBill::Internet),
        },
        _ => AssistantLook::OpenScreen {
            route: "/bills".to_owned(),
            asked: false,
            to_change: true,
        },
    };
    vec![AssistantAction::Look { look }]
}

fn remove(
    title: String,
    on: Option<NepaliDate>,
    plans: &[DayPlan],
    today: NepaliDate,
) -> Result<Vec<AssistantAction>, Refused> {
    let found = meant_for_removal(plans, &title, on, today);
    if found.is_empty() {
        return Err(Refused::NoPlan(title));
    }
    Ok(found
        .into_iter()
        .map(|(plan, date)| AssistantAction::Change {
            change: AssistantChange::RemovePlan {
                plan: as_saved(plan, date),
            },
        })
        .collect())
}

/// Ticks off the day that was named; or a plan's only day; or, for one that
/// repeats, the last day it was on.
fn tick(
    title: String,
    on: Option<NepaliDate>,
    plans: &[DayPlan],
    today: NepaliDate,
) -> Result<Vec<AssistantAction>, Refused> {
    let open: Vec<AssistantAction> = any_called(plans, &title)
        .into_iter()
        .filter_map(|plan| {
            let its_day = || match plan.recurrence {
                Recurrence::None => Some(plan.date),
                _ => plan.last_on(today),
            };
            let date = on.filter(|day| plan.occurs_on(*day)).or_else(its_day)?;
            (!plan.is_done_on(date)).then(|| AssistantAction::Change {
                change: AssistantChange::TickPlan {
                    plan: as_saved(plan, date),
                },
            })
        })
        .collect();
    if open.is_empty() {
        // Ticked off already, or not begun: its own page shows which.
        let look = see_plan(title, plans, today)?;
        return Ok(vec![AssistantAction::Look { look }]);
    }
    Ok(open)
}

/// Into the note called `to`, or today's: when none was named, or there is no
/// such note, which the card then says.
fn add_note(
    text: &str,
    to: Option<String>,
    notes: &[AssistantNote],
) -> Result<Vec<AssistantAction>, Refused> {
    let text = clip(text, NOTE);
    if text.is_empty() {
        return Err(Refused::Senseless);
    }
    let to = to.map(|name| named(&name)).transpose()?;
    let add = |to, missing| AssistantAction::Change {
        change: AssistantChange::AddNote {
            text: text.clone(),
            to,
            missing,
        },
    };
    let found = to
        .as_deref()
        .map(|name| titled(notes, |note| &note.title, name))
        .unwrap_or_default();
    if found.is_empty() {
        return Ok(vec![add(None, to)]);
    }
    Ok(found
        .into_iter()
        .map(|note| add(Some(note.clone()), None))
        .collect())
}

/// The plans `title` can mean, each with the day to know it by: those on the
/// day that was named, or else those still to come, or else those gone by, the
/// latest first.
fn meant_for_removal<'a>(
    plans: &'a [DayPlan],
    title: &str,
    on: Option<NepaliDate>,
    today: NepaliDate,
) -> Vec<(&'a DayPlan, NepaliDate)> {
    let found = any_called(plans, title);
    if let Some(on) = on {
        let there: Vec<_> = found
            .iter()
            .filter(|plan| plan.occurs_on(on))
            .map(|plan| (*plan, on))
            .collect();
        if !there.is_empty() {
            return there;
        }
    }
    let (mut coming, mut gone) = (Vec::new(), Vec::new());
    for plan in found {
        match next_on(plan, today) {
            Some(date) => coming.push((plan, date)),
            None => gone.push((plan, plan.date)),
        }
    }
    gone.reverse();
    if coming.is_empty() { gone } else { coming }
}

/// The next day a plan is on, unfinished. An overdue one has none.
fn next_on(plan: &DayPlan, today: NepaliDate) -> Option<NepaliDate> {
    upcoming_plans(std::slice::from_ref(plan), today, A_YEAR)
        .first()
        .map(|next| next.date)
        .filter(|date| *date >= today)
}

fn as_saved(plan: &DayPlan, date: NepaliDate) -> AssistantSaved {
    AssistantSaved {
        id: plan.id.clone(),
        title: plan.title.clone(),
        time: plan.time,
        date,
        recurrence: plan.recurrence,
    }
}

/// The page of the day a plan is next on, or of every plan where several go
/// by the name.
fn see_plan(title: String, plans: &[DayPlan], today: NepaliDate) -> Result<AssistantLook, Refused> {
    let route = match any_called(plans, &title).as_slice() {
        [] => return Err(Refused::NoPlan(title)),
        [plan] => {
            let NepaliDate { year, month, day } = next_on(plan, today).unwrap_or(plan.date);
            format!("/day?y={year}&m={month}&d={day}")
        }
        _ => "/events".to_owned(),
    };
    Ok(change_on(route))
}

fn named(name: &str) -> Result<String, Refused> {
    let name = clip(name, TITLE);
    if name.is_empty() {
        return Err(Refused::Senseless);
    }
    Ok(name)
}

/// The plan as it could be saved, or `None` when there is no title, or no
/// such day or time. Checked when it is understood and again when the user,
/// who can change it on the card, says yes.
pub fn sound_plan(mut plan: AssistantPlan) -> Option<AssistantPlan> {
    plan.title = clip(&plan.title, TITLE);
    let time_exists = plan
        .time
        .is_none_or(|time| time.hour < 24 && time.minute < 60);
    if plan.title.is_empty() || gregorian_date_from(plan.date).is_err() || !time_exists {
        return None;
    }
    plan.reminder = plan
        .reminder
        .filter(|before| plan.time.is_some() && Reminder::CHOICES.contains(before));
    Some(plan)
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;
    use sajilo_core::plan_move::{Length, MoveTo};
    use sajilo_core::planner::PlanTime;

    use super::*;

    const TODAY: NepaliDate = NepaliDate {
        year: 2083,
        month: 9,
        day: 12,
    };

    fn saved(id: &str, title: &str, day: u32) -> DayPlan {
        DayPlan {
            id: id.to_owned(),
            date: NepaliDate::new(2083, 9, day),
            title: title.to_owned(),
            time: None,
            reminder: None,
            note: String::new(),
            recurrence: Recurrence::None,
            created_at: DateTime::UNIX_EPOCH,
            done: std::collections::BTreeSet::default(),
        }
    }

    fn planned(title: &str, date: NepaliDate, hour: u32) -> AssistantPlan {
        AssistantPlan {
            title: title.to_owned(),
            date,
            time: Some(PlanTime { hour, minute: 0 }),
            recurrence: Recurrence::None,
            reminder: Some(0),
        }
    }

    const fn only(plans: &[DayPlan]) -> Saved<'_> {
        Saved {
            plans,
            notes: &[],
            bills: &[],
            numbers: &[],
            people: &[],
            own: None,
        }
    }

    fn act(meant: Meant, plans: &[DayPlan]) -> AssistantReply {
        checked(Understood::Act(meant), only(plans), TODAY)
    }

    fn saving(plan: AssistantPlan) -> Meant {
        Meant::SavePlan {
            plan,
            check: Vec::new(),
            or_put: None,
        }
    }

    const NOW: PlanTime = PlanTime { hour: 9, minute: 0 };

    fn putting_off(title: &str, days: i32) -> Meant {
        Meant::MovePlan {
            title: title.to_owned(),
            put: Put::on(MoveTo::By(Length::Days(days)), NOW),
        }
    }

    fn removing(title: &str, on: Option<NepaliDate>) -> Meant {
        Meant::RemovePlan {
            title: title.to_owned(),
            on,
        }
    }

    fn ticking(title: &str, on: Option<NepaliDate>) -> Meant {
        Meant::TickPlan {
            title: title.to_owned(),
            on,
        }
    }

    /// The plans and days a reply proposes to change.
    fn proposed(reply: &AssistantReply) -> Vec<(&str, u32)> {
        let actions = match reply {
            AssistantReply::Act { action, .. } => std::slice::from_ref(action),
            AssistantReply::Unsure { choices } => choices,
            _ => &[],
        };
        actions
            .iter()
            .filter_map(|action| match action {
                AssistantAction::Change {
                    change:
                        AssistantChange::RemovePlan { plan } | AssistantChange::TickPlan { plan },
                } => Some((plan.id.as_str(), plan.date.day)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_plan_still_to_come_is_removed_before_one_gone_by() {
        let plans = [
            saved("old", "Doctor", 2),
            saved("older", "Doctor", 1),
            saved("a", "Doctor", 13),
            saved("b", "Doctor", 20),
        ];
        let on = |day| Some(NepaliDate::new(2083, 9, day));
        let remove = |on, plans: &[DayPlan]| act(removing("doctor", on), plans);
        assert_eq!(
            proposed(&remove(None, &plans)),
            [("a", 13), ("b", 20)],
            "asks which"
        );
        assert_eq!(proposed(&remove(on(20), &plans)), [("b", 20)]);
        assert_eq!(proposed(&remove(on(2), &plans)), [("old", 2)]);
        assert_eq!(
            proposed(&remove(None, &plans[..2])),
            [("old", 2), ("older", 1)]
        );
        assert_eq!(
            remove(None, &[saved("a", "Dentist", 13)]),
            AssistantReply::NoPlan {
                title: "doctor".into()
            }
        );
    }

    #[test]
    fn a_repeating_plan_is_ticked_off_on_its_last_day() {
        let mut weekly = saved("a", "Doctor", 3);
        weekly.recurrence = Recurrence::Weekly;
        let plans = [weekly.clone()];
        assert_eq!(proposed(&act(ticking("doctor", None), &plans)), [("a", 10)]);
        let named = Some(NepaliDate::new(2083, 9, 3));
        assert_eq!(proposed(&act(ticking("doctor", named), &plans)), [("a", 3)]);

        weekly.set_done_on(NepaliDate::new(2083, 9, 10), true);
        let reply = act(ticking("doctor", None), &[weekly]);
        assert!(proposed(&reply).is_empty(), "done already");
        assert!(page(&reply).is_some());
    }

    #[test]
    fn a_bill_is_marked_paid_where_there_is_a_reminder_for_it() {
        let bill = |id: &str, service: &str, title: &str| SavedBill {
            service: service.to_owned(),
            due: AssistantDue {
                id: id.to_owned(),
                title: title.to_owned(),
                due: Some(TODAY),
                next: None,
            },
        };
        let bills = [
            bill("a", "subscription", "Netflix"),
            bill("b", "subscription", "Spotify"),
            bill("c", "rent", "Rent"),
        ];
        let paid = |service: &str, title: Option<&str>| {
            let meant = Meant::PayBill {
                service: service.to_owned(),
                title: title.map(str::to_owned),
            };
            let saved = Saved {
                bills: &bills,
                ..Saved::default()
            };
            match checked(Understood::Act(meant), saved, TODAY) {
                AssistantReply::Act { action, .. } => vec![action],
                AssistantReply::Unsure { choices } => choices,
                other => panic!("{other:?}"),
            }
            .into_iter()
            .map(|action| match action {
                AssistantAction::Change {
                    change: AssistantChange::PayBill { bill },
                } => bill.id,
                AssistantAction::Look { look } => format!("{look:?}"),
                other => panic!("{other:?}"),
            })
            .collect::<Vec<_>>()
        };
        assert_eq!(paid("rent", None), ["c"]);
        assert_eq!(paid("subscription", None), ["a", "b"]);
        assert_eq!(paid("subscription", Some("spotify")), ["b"]);
        assert_eq!(
            paid("electricity", None),
            ["Bill { bill: Some(Electricity) }"]
        );
        assert!(paid("water", None)[0].contains("/bills"));
    }

    #[test]
    fn water_is_logged_in_a_sensible_number_of_glasses() {
        let log = |glasses| act(Meant::LogWater { glasses }, &[]);
        assert!(matches!(
            log(2),
            AssistantReply::Act {
                action: AssistantAction::Change {
                    change: AssistantChange::LogWater {
                        glasses: 2,
                        ml: 500
                    }
                },
                ..
            }
        ));
        for glasses in [0, 9, 500, -5] {
            assert_eq!(log(glasses), AssistantReply::Unclear);
        }
    }

    #[test]
    fn a_note_goes_to_the_one_named_or_says_it_is_not_there() {
        let notes = [("n", "Shopping list"), ("m", "Ideas")].map(|(id, title)| AssistantNote {
            id: id.to_owned(),
            title: title.to_owned(),
        });
        let add = |to: Option<&str>| {
            let meant = Meant::AddNote {
                text: " Milk ".into(),
                to: to.map(str::to_owned),
            };
            let saved = Saved {
                notes: &notes,
                ..Saved::default()
            };
            match checked(Understood::Act(meant), saved, TODAY) {
                AssistantReply::Act {
                    action:
                        AssistantAction::Change {
                            change: AssistantChange::AddNote { text, to, missing },
                        },
                    ..
                } => {
                    assert_eq!(text, "Milk");
                    (to.map(|note| note.id), missing)
                }
                other => panic!("{other:?}"),
            }
        };
        assert_eq!(add(None), (None, None));
        assert_eq!(add(Some("shopping")), (Some("n".into()), None));
        assert_eq!(add(Some("Work")), (None, Some("Work".into())));
    }

    #[test]
    fn whatever_alters_something_is_only_ever_proposed() {
        let every = [
            Meant::WorldTime {
                place: "Qatar".into(),
            },
            Meant::Day { date: TODAY },
            Meant::Festival {
                name: "Dashain".into(),
            },
            Meant::Bill { bill: None },
            Meant::OpenScreen {
                route: "/bills".into(),
                asked: true,
            },
            saving(planned("Call", TODAY, 17)),
            Meant::SeePlan {
                title: Some("Doctor".into()),
            },
            putting_off("Doctor", 4),
            removing("Doctor", None),
            ticking("Doctor", None),
            Meant::AddNote {
                text: "Milk".into(),
                to: None,
            },
            Meant::SaveNumber {
                label: "PAN".into(),
                number: "301".into(),
                check: false,
            },
            Meant::SeeNumber {
                document: AssistantDocument::Pan,
                person: None,
                said: "pan".into(),
            },
            Meant::ChangeSetting {
                wanted: vec![Wanted::Tab {
                    route: "/radio".into(),
                    on_bar: true,
                }],
                check: false,
                page: "/settings?tab=modules".into(),
            },
        ];
        let plans = [saved("a", "Doctor", 13)];
        let all = Saved {
            own: Some(&Own::default()),
            ..only(&plans)
        };
        for meant in every {
            let AssistantReply::Act { action, .. } =
                checked(Understood::Act(meant.clone()), all, TODAY)
            else {
                panic!("{meant:?} should have come to one action");
            };
            let proposed = matches!(action, AssistantAction::Change { .. });
            assert_eq!(proposed, !meant.only_shows(), "{meant:?}");
        }
    }

    #[test]
    fn what_does_not_exist_is_dropped() {
        let nowhere = NepaliDate::new(2083, 13, 1);
        for meant in [
            Meant::Day { date: nowhere },
            Meant::WorldTime { place: " ".into() },
            Meant::OpenScreen {
                route: "/bank".into(),
                asked: true,
            },
            saving(planned("", TODAY, 17)),
            saving(planned("Call", nowhere, 17)),
            saving(planned("Call", TODAY, 24)),
        ] {
            assert_eq!(
                act(meant.clone(), &[]),
                AssistantReply::Unclear,
                "{meant:?}"
            );
        }
    }

    #[test]
    fn a_reminder_needs_a_time_and_an_offset_the_app_has() {
        let mut plan = planned("Call", TODAY, 17);
        plan.reminder = Some(7);
        assert_eq!(sound_plan(plan.clone()).unwrap().reminder, None);
        plan.reminder = Some(15);
        assert_eq!(sound_plan(plan.clone()).unwrap().reminder, Some(15));
        plan.time = None;
        assert_eq!(sound_plan(plan).unwrap().reminder, None);
    }

    #[test]
    fn a_plan_that_is_not_there_is_said_so() {
        assert_eq!(
            act(putting_off("Dentist", 4), &[saved("a", "Doctor", 13)]),
            AssistantReply::NoPlan {
                title: "Dentist".into()
            }
        );
    }

    #[test]
    fn two_plans_by_one_name_are_asked_about() {
        let plans = [saved("a", "Doctor", 13), saved("b", "Doctor", 20)];
        let AssistantReply::Unsure { choices } = act(putting_off("Doctor", 4), &plans) else {
            panic!("expected to be asked which");
        };
        assert_eq!(choices.len(), 2);
    }

    #[test]
    fn one_meaning_left_of_several_needs_no_question() {
        let understood = Understood::Unsure(vec![
            Meant::OpenScreen {
                route: "/bank".into(),
                asked: true,
            },
            Meant::Bill { bill: None },
        ]);
        assert!(matches!(
            checked(understood, only(&[]), TODAY),
            AssistantReply::Act { .. }
        ));
    }

    fn page(reply: &AssistantReply) -> Option<&str> {
        match reply {
            AssistantReply::Act {
                action:
                    AssistantAction::Look {
                        look: AssistantLook::OpenScreen { route, .. },
                    },
                ..
            } => Some(route),
            _ => None,
        }
    }

    #[test]
    fn a_plan_no_card_can_move_opens_its_own_day() {
        let mut weekly = saved("a", "Doctor", 6);
        weekly.recurrence = Recurrence::Weekly;
        let reply = act(putting_off("Doctor", 4), &[weekly]);
        assert_eq!(page(&reply), Some("/day?y=2083&m=9&d=13"), "its next day");

        let there = Meant::MovePlan {
            title: "Doctor".into(),
            put: Put::on(MoveTo::On(NepaliDate::new(2083, 9, 13)), NOW),
        };
        let reply = act(there, &[saved("a", "Doctor", 13)]);
        assert_eq!(page(&reply), Some("/day?y=2083&m=9&d=13"));
    }

    /// "dentist lai bholi 6 baje sara" is easily taken for a new plan.
    #[test]
    fn a_new_plan_by_the_name_of_a_saved_one_is_asked_about() {
        let new = |title: &str| Meant::SavePlan {
            plan: planned(title, NepaliDate::new(2083, 9, 14), 18),
            check: Vec::new(),
            or_put: Some(Put {
                to: Some(MoveTo::On(NepaliDate::new(2083, 9, 14))),
                times: vec![PlanTime {
                    hour: 18,
                    minute: 0,
                }],
                asked_at: NOW,
            }),
        };
        let kinds = |title: &str, plans: &[DayPlan]| -> Vec<&'static str> {
            let reply = act(new(title), plans);
            let actions = match &reply {
                AssistantReply::Act { action, .. } => std::slice::from_ref(action),
                AssistantReply::Unsure { choices } => choices,
                other => panic!("{other:?}"),
            };
            let kind = |action: &AssistantAction| match action {
                AssistantAction::Change { change } => match change {
                    AssistantChange::SavePlan { .. } => "new",
                    AssistantChange::MovePlan { .. } => "move",
                    other => panic!("{other:?}"),
                },
                other => panic!("{other:?}"),
            };
            actions.iter().map(kind).collect()
        };
        let doctor = saved("a", "Doctor", 20);
        assert_eq!(
            kinds("doctor", std::slice::from_ref(&doctor)),
            ["new", "move"]
        );
        assert_eq!(kinds("dentist", std::slice::from_ref(&doctor)), ["new"]);
        // Over, done, or every week: not one to be put elsewhere.
        assert_eq!(kinds("doctor", &[saved("a", "Doctor", 5)]), ["new"]);
        let mut done = doctor.clone();
        done.set_done_on(done.date, true);
        assert_eq!(kinds("doctor", &[done]), ["new"]);
        let weekly = DayPlan {
            recurrence: Recurrence::Weekly,
            ..doctor
        };
        assert_eq!(kinds("doctor", &[weekly]), ["new"]);
    }

    #[test]
    fn plans_of_one_name_are_looked_for_on_the_page_of_all() {
        let plans = [saved("a", "Doctor", 13), saved("b", "Doctor", 20)];
        let see = Meant::SeePlan {
            title: Some("doctor".into()),
        };
        assert_eq!(page(&act(see, &plans)), Some("/events"));
    }

    #[test]
    fn several_answers_stand_together_and_pages_are_picked_from() {
        let time = |place: &str| Meant::WorldTime {
            place: place.into(),
        };
        let open = |route: &str| Meant::OpenScreen {
            route: route.into(),
            asked: true,
        };
        let all = |meant| checked(Understood::Together(meant), only(&[]), TODAY);
        assert!(matches!(
            all(vec![time("Qatar"), time("Japan")]),
            AssistantReply::Together { looks } if looks.len() == 2
        ));
        assert_eq!(
            page(&all(vec![open("/news"), open("/news")])),
            Some("/news")
        );
        assert!(matches!(
            all(vec![open("/news"), open("/radio")]),
            AssistantReply::Unsure { choices } if choices.len() == 2
        ));
        assert_eq!(all(vec![time(" "), time("")]), AssistantReply::Unclear);
    }

    #[test]
    fn a_change_never_hides_among_answers() {
        let mixed = vec![
            Meant::Day { date: TODAY },
            saving(planned("Call", TODAY, 17)),
        ];
        assert!(matches!(
            checked(Understood::Together(mixed), only(&[]), TODAY),
            AssistantReply::Unsure { .. }
        ));
    }

    #[test]
    fn a_missing_plan_is_said_whatever_is_done_instead() {
        let instead = |meant| {
            checked(
                Understood::Instead {
                    missing: "Dentist".into(),
                    meant,
                },
                only(&[]),
                TODAY,
            )
        };
        assert!(matches!(
            instead(saving(planned("Dentist", TODAY, 17))),
            AssistantReply::Act { missing: Some(title), .. } if title == "Dentist"
        ));
        let missing = AssistantReply::NoPlan {
            title: "Dentist".into(),
        };
        let open = Meant::OpenScreen {
            route: "/events".into(),
            asked: true,
        };
        assert_eq!(instead(open), missing);
        assert_eq!(instead(saving(planned("", TODAY, 17))), missing);
    }

    #[test]
    fn every_screen_is_one_the_app_has() {
        let app = include_str!("../../../src/App.tsx");
        for screen in SCREENS {
            assert!(app.contains(&format!("path: \"{screen}\"")), "{screen}");
        }
    }
}
