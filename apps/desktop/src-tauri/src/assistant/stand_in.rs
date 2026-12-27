//! An engine that knows a few whole sentences, for development builds and
//! tests. It exists to bring up every state of the assistant's window without
//! a model: it matches a sentence exactly or not at all, and never opens the
//! microphone.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use chrono::Days;
use sajilo_api::assistant::{AssistantAction, AssistantHeard, AssistantPlan, AssistantReply};
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::{gregorian_date_from, nepali_date_from};
use sajilo_core::planner::{PlanTime, Recurrence};

use super::{End, Ends, Engine, Hearing, Result};

pub struct StandIn;

/// What it "hears", one after the other, whatever is said. `None` is a
/// request nobody spoke.
const SPOKEN: [Option<&str>; 5] = [
    Some("कतारमा अहिले कति बज्यो"),
    Some("भोलि बेलुका ५ बजे आमालाई फोन गर्नु छ"),
    Some("नबिल"),
    Some("बानेश्वरमा अहिले कति बज्यो"),
    None,
];
/// How long it "listens" before stopping by itself.
const LISTENS: Duration = Duration::from_millis(2500);

static NEXT: AtomicUsize = AtomicUsize::new(0);

impl Engine for StandIn {
    fn understand(&self, request: &str, today: NepaliDate) -> Result<AssistantReply> {
        let request = request
            .trim()
            .trim_end_matches(['?', '।', '.'])
            .trim_end()
            .to_lowercase();
        let action = match request.as_str() {
            "कतारमा अहिले कति बज्यो" | "qatar ma ahile kati bajyo" => {
                AssistantAction::WorldTime {
                    place: "Qatar".to_owned(),
                }
            }
            // A place no clock is kept for, so the window has to ask.
            "बानेश्वरमा अहिले कति बज्यो" | "baneshwor ma ahile kati bajyo" => {
                AssistantAction::WorldTime {
                    place: "Baneshwor".to_owned(),
                }
            }
            "आज कति गते हो" | "aaja kati gate ho" => {
                AssistantAction::Day { date: today }
            }
            "भोलि बेलुका ५ बजे आमालाई फोन गर्नु छ" => {
                call_mother(today, "आमालाई फोन")?
            }
            "bholi 5 baje aama lai phone garnu xa" => call_mother(today, "aama lai phone")?,
            "नबिल" | "nabil" => {
                return Ok(AssistantReply::Unsure {
                    choices: ["/bazar", "/news"]
                        .map(|route| AssistantAction::OpenScreen {
                            route: route.to_owned(),
                        })
                        .to_vec(),
                });
            }
            _ => return Ok(AssistantReply::Unclear),
        };
        Ok(AssistantReply::Act { action })
    }

    fn hearing(&self) -> Option<&dyn Hearing> {
        Some(self)
    }

    fn is_stand_in(&self) -> bool {
        true
    }
}

impl Hearing for StandIn {
    fn hear(&self, ends: &Ends) -> Result<AssistantHeard> {
        if ends.wait(LISTENS) == Some(End::Cancel) {
            return Ok(AssistantHeard::Cancelled);
        }
        let turn = NEXT.fetch_add(1, Ordering::Relaxed) % SPOKEN.len();
        Ok(
            SPOKEN[turn].map_or(AssistantHeard::Nothing, |text| AssistantHeard::Words {
                text: text.to_owned(),
            }),
        )
    }
}

/// Tomorrow at five in the evening.
fn call_mother(today: NepaliDate, title: &str) -> Result<AssistantAction> {
    let tomorrow = gregorian_date_from(today)
        .ok()
        .and_then(|day| day.checked_add_days(Days::new(1)))
        .and_then(|day| nepali_date_from(day).ok())
        .ok_or("No tomorrow in the calendar.")?;
    Ok(AssistantAction::SavePlan {
        plan: AssistantPlan {
            title: title.to_owned(),
            date: tomorrow,
            time: Some(PlanTime {
                hour: 17,
                minute: 0,
            }),
            recurrence: Recurrence::None,
            reminder: Some(0),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The last day of Mangsir 2083, so "tomorrow" crosses into Poush.
    const TODAY: NepaliDate = NepaliDate {
        year: 2083,
        month: 8,
        day: 29,
    };

    fn asked(request: &str) -> AssistantReply {
        StandIn.understand(request, TODAY).unwrap()
    }

    #[test]
    fn a_plan_is_only_ever_proposed_with_its_day_worked_out() {
        let AssistantReply::Act {
            action: AssistantAction::SavePlan { plan },
        } = asked("भोलि बेलुका ५ बजे आमालाई फोन गर्नु छ")
        else {
            panic!("expected a plan to confirm");
        };
        let day = gregorian_date_from(plan.date).unwrap() - gregorian_date_from(TODAY).unwrap();
        assert_eq!(day.num_days(), 1);
        assert_eq!(
            plan.time,
            Some(PlanTime {
                hour: 17,
                minute: 0
            })
        );
    }

    #[test]
    fn typed_and_spoken_requests_come_to_the_same_answer() {
        assert_eq!(
            asked("कतारमा अहिले कति बज्यो?"),
            asked("Qatar ma ahile kati bajyo")
        );
    }

    #[test]
    fn it_answers_a_known_sentence_or_none() {
        assert_eq!(asked("आज कति गते"), AssistantReply::Unclear);
        assert_eq!(asked(""), AssistantReply::Unclear);
    }

    #[test]
    fn everything_it_hears_it_also_understands() {
        for spoken in SPOKEN.into_iter().flatten() {
            assert_ne!(asked(spoken), AssistantReply::Unclear, "{spoken}");
        }
    }

    #[test]
    fn a_cancelled_request_is_not_heard() {
        let ends = Ends::default();
        ends.end(End::Cancel);
        assert_eq!(StandIn.hear(&ends), Ok(AssistantHeard::Cancelled));
    }
}
