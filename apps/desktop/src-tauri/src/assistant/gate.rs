//! The one door every change goes through.
//!
//! Whatever would save or alter something is put here when it is shown, and
//! only a yes to exactly that takes it out again, once. A second click, a yes
//! to something no longer on screen, or one nobody was asked about finds
//! nothing here and changes nothing.

use sajilo_api::assistant::{AssistantAction, AssistantChange, AssistantReply, AssistantYes};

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
                AssistantAction::Look { .. } => None,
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

/// A plan can be put right on its card, so any plan answers one; a move only
/// to a day that was shown.
fn answers(yes: &AssistantYes, change: &AssistantChange) -> bool {
    match (yes, change) {
        (AssistantYes::SavePlan { .. }, AssistantChange::SavePlan { .. }) => true,
        (AssistantYes::MovePlan { id, date }, AssistantChange::MovePlan { moving }) => {
            moving.id == *id && moving.days.iter().any(|day| day.date == *date)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use sajilo_api::assistant::{AssistantLook, AssistantMove, AssistantPlan};
    use sajilo_core::NepaliDate;
    use sajilo_core::plan_move::{CountedFrom, MovedDay};
    use sajilo_core::planner::Recurrence;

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
        assert!(gate.take(&move_to("a", DAY)).is_some());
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
