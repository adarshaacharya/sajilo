//! The one door every change goes through.
//!
//! Whatever would save or alter something is put here when it is shown, and
//! only a yes to exactly that takes it out again, once. A second click, a yes
//! to something no longer on screen, or one nobody was asked about finds
//! nothing here and changes nothing.

use sajilo_api::assistant::{AssistantAction, AssistantChange, AssistantReply, AssistantYes};
use sajilo_core::plan_move::MovedDay;

/// The changes on screen, waiting for a yes.
#[derive(Default)]
pub struct Gate(Vec<AssistantChange>);

impl Gate {
    pub const fn new() -> Self {
        Self(Vec::new())
    }

    /// Holds the changes in `reply`, in place of whatever was there.
    pub fn offer(&mut self, reply: &AssistantReply) {
        let actions = match reply {
            AssistantReply::Act { action, .. } => std::slice::from_ref(action),
            AssistantReply::Unsure { choices } => choices,
            AssistantReply::Together { .. }
            | AssistantReply::Perhaps { .. }
            | AssistantReply::NoPlan { .. }
            | AssistantReply::Several
            | AssistantReply::Help
            | AssistantReply::Unclear
            | AssistantReply::Beyond => &[],
        };
        self.0 = actions
            .iter()
            .filter_map(|action| match action {
                AssistantAction::Change { change } => Some(change.clone()),
                AssistantAction::Look { .. } | AssistantAction::Do { .. } => None,
            })
            .collect();
    }

    /// Forgets what was offered: the window closed, or something new is asked.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Whether `yes` answers something on offer. If so everything offered is
    /// taken away, so it can't be answered twice.
    pub fn take(&mut self, yes: &AssistantYes) -> Option<Vec<AssistantChange>> {
        self.0
            .iter()
            .any(|change| answers(yes, change))
            .then(|| std::mem::take(&mut self.0))
    }

    /// Puts back what a yes took, when it couldn't be carried out, unless
    /// something else was asked meanwhile.
    pub fn put_back(&mut self, offered: Vec<AssistantChange>) {
        if self.0.is_empty() {
            self.0 = offered;
        }
    }
}

/// A plan can be put right on its card, and so can a note's words and
/// a number; which plan, day, note or document it is about can't.
fn answers(yes: &AssistantYes, change: &AssistantChange) -> bool {
    match (yes, change) {
        (AssistantYes::SavePlan { .. }, AssistantChange::SavePlan { .. }) => true,
        (AssistantYes::MovePlan { id, date, time }, AssistantChange::MovePlan { moving }) => {
            let there = |day: &MovedDay| day.date == *date && day.time == *time;
            moving.id == *id && moving.days.iter().any(there)
        }
        (AssistantYes::RemovePlan { id }, AssistantChange::RemovePlan { plan }) => plan.id == *id,
        (AssistantYes::TickPlan { id, date }, AssistantChange::TickPlan { plan }) => {
            plan.id == *id && plan.date == *date
        }
        (AssistantYes::AddNote { to, .. }, AssistantChange::AddNote { to: shown, .. }) => {
            shown.as_ref().map(|note| &note.id) == to.as_ref()
        }
        (AssistantYes::PayBill { id }, AssistantChange::PayBill { bill }) => bill.id == *id,
        (AssistantYes::LogWater { glasses }, AssistantChange::LogWater { glasses: shown, .. }) => {
            glasses == shown
        }
        // The number and its name can be put right; whose it is can't.
        (
            AssistantYes::SaveNumber { number, .. },
            AssistantChange::SaveNumber { number: shown, .. },
        ) => number.document == shown.document && number.person == shown.person,
        (
            AssistantYes::ChangeSetting { setting },
            AssistantChange::ChangeSetting { setting: shown, .. },
        ) => setting == shown,
        (
            AssistantYes::SetPriceAlert { alert },
            AssistantChange::SetPriceAlert { alert: shown, .. },
        ) => alert == shown,
        (AssistantYes::ResetStopwatch, AssistantChange::ResetStopwatch) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use sajilo_api::assistant::{
        AssistantLook, AssistantMove, AssistantNote, AssistantPlan, AssistantSaved,
        AssistantSetting, AssistantSettingName, AssistantValue,
    };
    use sajilo_core::NepaliDate;
    use sajilo_core::plan_move::CountedFrom;
    use sajilo_core::planner::{PlanTime, Recurrence};

    use super::*;

    const DAY: NepaliDate = NepaliDate {
        year: 2083,
        month: 9,
        day: 16,
    };

    fn plan() -> AssistantPlan {
        AssistantPlan {
            title: "Call".to_owned(),
            date: DAY,
            time: None,
            recurrence: Recurrence::None,
            reminder: None,
        }
    }

    fn saving() -> AssistantReply {
        AssistantReply::Act {
            action: AssistantAction::Change {
                change: AssistantChange::SavePlan {
                    plan: plan(),
                    check: Vec::new(),
                },
            },
            missing: None,
        }
    }

    fn moving() -> AssistantReply {
        AssistantReply::Act {
            action: AssistantAction::Change {
                change: AssistantChange::MovePlan {
                    moving: AssistantMove {
                        id: "a".to_owned(),
                        title: "Doctor".to_owned(),
                        time: None,
                        date: NepaliDate::new(2083, 9, 13),
                        days: vec![MovedDay {
                            date: DAY,
                            time: None,
                            counted_from: CountedFrom::Today,
                        }],
                    },
                },
            },
            missing: None,
        }
    }

    fn move_to(id: &str, date: NepaliDate) -> AssistantYes {
        AssistantYes::MovePlan {
            id: id.to_owned(),
            date,
            time: None,
        }
    }

    #[test]
    fn a_second_yes_finds_nothing() {
        let mut gate = Gate::new();
        gate.offer(&saving());
        let yes = AssistantYes::SavePlan { plan: plan() };
        assert!(gate.take(&yes).is_some());
        assert!(gate.take(&yes).is_none());
    }

    #[test]
    fn nothing_is_done_that_was_not_asked_about() {
        let mut gate = Gate::new();
        let save = AssistantYes::SavePlan { plan: plan() };
        assert!(gate.take(&save).is_none());

        gate.offer(&moving());
        assert!(gate.take(&save).is_none());
        assert!(gate.take(&move_to("b", DAY)).is_none());
        assert!(
            gate.take(&move_to("a", NepaliDate::new(2083, 9, 17)))
                .is_none()
        );
        let at_night = AssistantYes::MovePlan {
            id: "a".to_owned(),
            date: DAY,
            time: Some(PlanTime {
                hour: 23,
                minute: 0,
            }),
        };
        assert!(gate.take(&at_night).is_none());
        assert!(gate.take(&move_to("a", DAY)).is_some());
    }

    fn act(change: AssistantChange) -> AssistantReply {
        AssistantReply::Act {
            action: AssistantAction::Change { change },
            missing: None,
        }
    }

    #[test]
    fn a_yes_is_to_that_plan_that_day_and_that_note() {
        let doctor = AssistantSaved {
            id: "a".to_owned(),
            title: "Doctor".to_owned(),
            time: None,
            date: DAY,
            recurrence: Recurrence::Weekly,
        };
        let (remove, tick) = (
            |id: &str| AssistantYes::RemovePlan { id: id.to_owned() },
            |date| AssistantYes::TickPlan {
                id: "a".to_owned(),
                date,
            },
        );
        let mut gate = Gate::new();
        gate.offer(&act(AssistantChange::TickPlan {
            plan: doctor.clone(),
        }));
        assert!(gate.take(&remove("a")).is_none(), "ticked, not removed");
        assert!(
            gate.take(&tick(NepaliDate::new(2083, 9, 17))).is_none(),
            "another day of it"
        );
        assert!(gate.take(&tick(DAY)).is_some());

        gate.offer(&act(AssistantChange::RemovePlan { plan: doctor }));
        assert!(gate.take(&remove("b")).is_none());
        assert!(gate.take(&remove("a")).is_some());

        let add = |to: Option<&str>| AssistantYes::AddNote {
            text: "Milk and eggs".to_owned(),
            to: to.map(str::to_owned),
        };
        gate.offer(&act(AssistantChange::AddNote {
            text: "Milk".to_owned(),
            to: Some(AssistantNote {
                id: "n".to_owned(),
                title: "Shopping".to_owned(),
            }),
            missing: None,
        }));
        assert!(gate.take(&add(None)).is_none(), "today's, not that one");
        assert!(gate.take(&add(Some("n"))).is_some(), "its words put right");
    }

    #[test]
    fn a_yes_to_one_setting_is_none_to_another() {
        let theme = |choice: &str| AssistantSetting::Set {
            name: AssistantSettingName::Theme,
            from: None,
            to: AssistantValue::Choice {
                choice: choice.to_owned(),
            },
        };
        let yes = |choice| AssistantYes::ChangeSetting {
            setting: theme(choice),
        };
        let mut gate = Gate::new();
        gate.offer(&act(AssistantChange::ChangeSetting {
            setting: theme("light"),
            check: false,
        }));
        assert!(gate.take(&yes("dark")).is_none());
        assert!(gate.take(&yes("light")).is_some());
        assert!(gate.take(&yes("light")).is_none(), "once");
    }

    #[test]
    fn a_new_request_withdraws_the_last_one() {
        let mut gate = Gate::new();
        gate.offer(&saving());
        gate.offer(&AssistantReply::Act {
            action: AssistantAction::Look {
                look: AssistantLook::Day { date: DAY },
            },
            missing: None,
        });
        assert!(
            gate.take(&AssistantYes::SavePlan { plan: plan() })
                .is_none()
        );
    }

    #[test]
    fn a_yes_that_failed_can_be_tried_again() {
        let mut gate = Gate::new();
        gate.offer(&saving());
        let yes = AssistantYes::SavePlan { plan: plan() };
        let offered = gate.take(&yes).unwrap();
        gate.put_back(offered);
        assert!(gate.take(&yes).is_some());
    }
}
