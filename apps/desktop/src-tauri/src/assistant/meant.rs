//! From what an engine understood to what the window may show.
//!
//! A model can come back with a screen that doesn't exist, a 32nd of a month
//! or an empty title. Everything it says is checked here against Sajilo's own
//! data, and what doesn't hold is dropped, never guessed at.

use sajilo_api::assistant::{
    AssistantAction, AssistantBill, AssistantChange, AssistantLook, AssistantMove, AssistantPlan,
    AssistantReply,
};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::gregorian_date_from;
use sajilo_core::limits::{TITLE, clip};
use sajilo_core::plan_move::{days_later, plans_called};
use sajilo_core::planner::{DayPlan, Reminder};

/// More than this to pick from is asked again rather than listed.
const MOST_CHOICES: usize = 4;

/// Every screen that can be opened by a request; the test below keeps it to
/// the app's own routes. A `?` after one picks a part of that screen.
const SCREENS: [&str; 21] = [
    "/",
    "/converter",
    "/day",
    "/events",
    "/weather",
    "/news",
    "/bazar",
    "/rashifal",
    "/radio",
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

/// What an engine made of a request, before any of it is checked.
#[derive(Debug, Clone, PartialEq)]
pub enum Understood {
    Act(Meant),
    /// More than one thing fits.
    Unsure(Vec<Meant>),
    /// Nothing fits.
    Unclear,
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
    OpenScreen {
        route: String,
    },
    SavePlan(AssistantPlan),
    /// Puts a saved plan off by some days.
    MovePlan {
        title: String,
        days: u32,
    },
}

/// Checks what was understood against the user's plans and the calendar.
pub fn checked(understood: Understood, plans: &[DayPlan], today: NepaliDate) -> AssistantReply {
    match understood {
        Understood::Act(meant) => match check(meant, plans, today) {
            Ok(actions) => reply(actions),
            Err(Refused::NoPlan(title)) => AssistantReply::NoPlan { title },
            Err(Refused::Senseless) => AssistantReply::Unclear,
        },
        Understood::Unsure(meant) => reply(
            meant
                .into_iter()
                .filter_map(|meant| check(meant, plans, today).ok())
                .flatten()
                .collect(),
        ),
        Understood::Unclear => AssistantReply::Unclear,
    }
}

fn reply(mut actions: Vec<AssistantAction>) -> AssistantReply {
    match actions.len() {
        0 => AssistantReply::Unclear,
        1 => AssistantReply::Act {
            action: actions.remove(0),
        },
        _ => {
            actions.truncate(MOST_CHOICES);
            AssistantReply::Unsure { choices: actions }
        }
    }
}

enum Refused {
    /// It can't be done as said: a date, name or screen that doesn't exist.
    Senseless,
    NoPlan(String),
}

/// The actions one meaning comes to: more than one when several plans go by
/// the name.
fn check(
    meant: Meant,
    plans: &[DayPlan],
    today: NepaliDate,
) -> Result<Vec<AssistantAction>, Refused> {
    let look = |look| Ok(vec![AssistantAction::Look { look }]);
    match meant {
        Meant::WorldTime { place } => look(AssistantLook::WorldTime {
            place: named(&place)?,
        }),
        Meant::Day { date } => {
            gregorian_date_from(date).map_err(|_| Refused::Senseless)?;
            look(AssistantLook::Day { date })
        }
        Meant::Festival { name } => look(AssistantLook::Festival {
            name: named(&name)?,
        }),
        Meant::Bill { bill } => look(AssistantLook::Bill { bill }),
        Meant::OpenScreen { route } => {
            let screen = route.split('?').next().unwrap_or_default();
            if !SCREENS.contains(&screen) {
                return Err(Refused::Senseless);
            }
            look(AssistantLook::OpenScreen { route })
        }
        Meant::SavePlan(plan) => {
            let plan = sound_plan(plan).ok_or(Refused::Senseless)?;
            Ok(vec![AssistantAction::Change {
                change: AssistantChange::SavePlan { plan },
            }])
        }
        Meant::MovePlan { title, days } => {
            let title = named(&title)?;
            let found = plans_called(plans, &title);
            if found.is_empty() {
                return Err(Refused::NoPlan(title));
            }
            Ok(found
                .into_iter()
                .filter_map(|plan| {
                    let days = days_later(plan.date, today, days);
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
                .collect())
        }
    }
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
    use sajilo_core::planner::{PlanTime, Recurrence};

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

    fn act(meant: Meant, plans: &[DayPlan]) -> AssistantReply {
        checked(Understood::Act(meant), plans, TODAY)
    }

    /// Whether carrying it out would alter what the user has saved. Spelled
    /// out for each, so a new one doesn't build until someone has decided.
    fn alters(meant: &Meant) -> bool {
        match meant {
            Meant::WorldTime { .. }
            | Meant::Day { .. }
            | Meant::Festival { .. }
            | Meant::Bill { .. }
            | Meant::OpenScreen { .. } => false,
            Meant::SavePlan(_) | Meant::MovePlan { .. } => true,
        }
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
            },
            Meant::SavePlan(planned("Call", TODAY, 17)),
            Meant::MovePlan {
                title: "Doctor".into(),
                days: 4,
            },
        ];
        for meant in every {
            let AssistantReply::Act { action } = act(meant.clone(), &[saved("a", "Doctor", 13)])
            else {
                panic!("{meant:?} should have come to one action");
            };
            let proposed = matches!(action, AssistantAction::Change { .. });
            assert_eq!(proposed, alters(&meant), "{meant:?}");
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
            },
            Meant::SavePlan(planned("", TODAY, 17)),
            Meant::SavePlan(planned("Call", nowhere, 17)),
            Meant::SavePlan(planned("Call", TODAY, 24)),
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
        let moving = Meant::MovePlan {
            title: "Dentist".into(),
            days: 4,
        };
        assert_eq!(
            act(moving, &[saved("a", "Doctor", 13)]),
            AssistantReply::NoPlan {
                title: "Dentist".into()
            }
        );
    }

    #[test]
    fn two_plans_by_one_name_are_asked_about() {
        let moving = Meant::MovePlan {
            title: "Doctor".into(),
            days: 4,
        };
        let plans = [saved("a", "Doctor", 13), saved("b", "Doctor", 20)];
        let AssistantReply::Unsure { choices } = act(moving, &plans) else {
            panic!("expected to be asked which");
        };
        assert_eq!(choices.len(), 2);
    }

    #[test]
    fn one_meaning_left_of_several_needs_no_question() {
        let understood = Understood::Unsure(vec![
            Meant::OpenScreen {
                route: "/bank".into(),
            },
            Meant::Bill { bill: None },
        ]);
        assert!(matches!(
            checked(understood, &[], TODAY),
            AssistantReply::Act { .. }
        ));
    }

    #[test]
    fn every_screen_is_one_the_app_has() {
        let app = include_str!("../../../src/App.tsx");
        for screen in SCREENS {
            assert!(app.contains(&format!("path: \"{screen}\"")), "{screen}");
        }
    }
}
