//! An engine that knows a few whole sentences, for development builds and
//! tests. It exists to bring up every state of the assistant's window without
//! a model: it matches a sentence exactly or not at all, and never opens the
//! microphone.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use chrono::Days;
use sajilo_api::alerts::AlertDirection;
use sajilo_api::assistant::{
    AssistantBill, AssistantDeed, AssistantDocument, AssistantHeard, AssistantList, AssistantLook,
    AssistantMicrophone, AssistantPart, AssistantPlan, AssistantSettingName, AssistantValue,
    AssistantVolume, AssistantWatch,
};
use sajilo_api::assistant_releases::{FileRole, Release, ReleaseFile};
use sajilo_api::rashifal::RashiSign;
use sajilo_core::NepaliDate;
use sajilo_core::calendar::bikram_sambat::{gregorian_date_from, nepali_date_from};
use sajilo_core::plan_move::{Length, MoveTo, Put};
use sajilo_core::planner::{PlanTime, Recurrence};

use super::meant::{Meant, Understood};
use super::model::voice::Voice;
use super::own::Wanted;
use super::parts::{Broke, Source};
use super::steps::{Call, Part, Reading, Step};
use super::{End, Ends, Engine, Heard, Hearing, Request, Result, Speaking};

pub struct StandIn;

const MB: u64 = 1_000_000;

/// Downloads nothing: it fills small files with zeros, slowly enough to
/// watch. A file called `offline` or `full` in their folder makes it act as
/// if the internet were away or the disk full, and `looks-it-over` as if the
/// system were still checking the programs.
impl Source for StandIn {
    fn release(&self, part: AssistantPart) -> Option<Release> {
        let (name, size) = match part {
            AssistantPart::Understands => ("understands", 5 * MB),
            AssistantPart::Hears => ("hears", 4 * MB),
            AssistantPart::ManVoice => ("man-voice", MB),
            AssistantPart::WomanVoice => ("woman-voice", MB),
        };
        Some(Release {
            version: "1.0".to_owned(),
            min_app: None,
            sure_from: None,
            files: vec![ReleaseFile {
                role: FileRole::Model,
                sha256: name.to_owned(),
                size,
                urls: Vec::new(),
            }],
        })
    }

    fn is_limited(&self, folder: &Path) -> bool {
        folder.join("limited").exists()
    }

    fn runs(&self, part: AssistantPart, folder: &Path) -> bool {
        while folder.join("looks-it-over").exists() {
            std::thread::sleep(Duration::from_millis(5));
        }
        let voice = matches!(part, AssistantPart::ManVoice | AssistantPart::WomanVoice);
        let mark = if voice { "no-voice" } else { "too-old" };
        !folder.join(mark).exists()
    }

    fn room(&self, folder: &Path) -> u64 {
        if folder.join("full").exists() {
            6 * MB
        } else {
            u64::MAX
        }
    }

    fn fetch(
        &self,
        file: &ReleaseFile,
        to: &Path,
        stop: &AtomicBool,
        more: &(dyn Fn() + Sync),
    ) -> std::result::Result<(), Broke> {
        let other = |error: std::io::Error| Broke::Other(error.to_string());
        let mut here = OpenOptions::new()
            .create(true)
            .append(true)
            .open(to)
            .map_err(other)?;
        let mut left = file
            .size
            .saturating_sub(here.metadata().map_err(other)?.len());
        while left > 0 {
            if stop.load(Ordering::SeqCst) {
                return Err(Broke::Stopped);
            }
            if to.with_file_name("offline").exists() {
                return Err(Broke::Offline);
            }
            let some = left.min(MB / 10);
            here.write_all(&vec![0; usize::try_from(some).unwrap_or(0)])
                .map_err(other)?;
            left -= some;
            more();
            if !cfg!(test) {
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        Ok(())
    }
}

/// What it "hears", one after the other, whatever is said. `None` is a
/// request nobody spoke.
const SPOKEN: [Option<&str>; 11] = [
    Some("नेप्से कति छ"),
    Some("आज कति गति हो"),
    Some("कतारमा अहिले कति बज्यो"),
    Some("बिजुलीको बिल कति आयो"),
    Some("माघे संक्रान्ति कहिले हो"),
    Some("बिल खोल"),
    Some("भोलि बेलुका ५ बजे आमालाई फोन गर्नु छ"),
    Some("आमालाई फोन चार दिन पछि सार"),
    Some("नबिल"),
    Some("बानेश्वरमा अहिले कति बज्यो"),
    None,
];
/// Two steps, the second with what the first finds.
const LOOK_AND_NOTE: &str = "nepse herera note ma lekha";
/// How long it "listens" before stopping by itself.
const LISTENS: Duration = Duration::from_secs(6);

static NEXT: AtomicUsize = AtomicUsize::new(0);

impl Engine for StandIn {
    fn understand(&self, request: &Request) -> Result<Reading> {
        let parts = if request.text.trim() == LOOK_AND_NOTE {
            vec![named("nepse kati cha", request.today)?]
        } else {
            request
                .text
                .split(" ani ")
                .flat_map(|text| text.split(" अनि "))
                .map(|text| named(text, request.today))
                .collect::<Result<_>>()?
        };
        Ok(Reading {
            text: request.text.to_owned(),
            parts,
        })
    }

    /// One sentence needs what was found.
    fn go_on(&self, request: &Request, done: &[Step]) -> Result<Reading> {
        let mut parts = Vec::new();
        if request.text.trim() == LOOK_AND_NOTE
            && let [Step { results, .. }] = done
            && !results.iter().any(|result| result.contains("error"))
        {
            parts.push(Part {
                calls: vec![call("note")],
                understood: Understood::Act(Meant::AddNote {
                    text: format!("NEPSE {}", results.join(" ")),
                    to: None,
                }),
            });
        }
        Ok(Reading {
            text: request.text.to_owned(),
            parts,
        })
    }

    fn hearing(&self) -> Option<&dyn Hearing> {
        Some(self)
    }

    /// With the voice the environment names, to hear one without the rest.
    fn speaking(&self) -> Option<&dyn Speaking> {
        static VOICE: OnceLock<Option<Voice>> = OnceLock::new();
        VOICE
            .get_or_init(Voice::from_env)
            .as_ref()
            .map(|voice| voice as &dyn Speaking)
    }

    fn is_stand_in(&self) -> bool {
        true
    }
}

fn call(name: &str) -> Call {
    Call {
        name: name.to_owned(),
        args: serde_json::Map::new(),
    }
}

/// One thing asked for, under its own words.
fn named(text: &str, today: NepaliDate) -> Result<Part> {
    let understood = understood(text, today)?;
    Ok(match understood {
        Understood::Act(_) | Understood::Unsure(_) => Part {
            calls: vec![call(text)],
            understood,
        },
        _ => Part::alone(understood),
    })
}

fn understood(request: &str, today: NepaliDate) -> Result<Understood> {
    let request = request
        .trim()
        .trim_end_matches(['?', '।', '.'])
        .trim_end()
        .to_lowercase();
    let meant = match request.as_str() {
        "कतारमा अहिले कति बज्यो" | "qatar ma ahile kati bajyo" => {
            Meant::WorldTime {
                place: "Qatar".to_owned(),
            }
        }
        // A place no clock is kept for, so the window has to ask.
        "बानेश्वरमा अहिले कति बज्यो" | "baneshwor ma ahile kati bajyo" => {
            Meant::WorldTime {
                place: "Baneshwor".to_owned(),
            }
        }
        "आज कति गते हो" | "aaja kati gate ho" => Meant::Day { date: today },
        "माघे संक्रान्ति कहिले हो" | "maghe sankranti kahile ho" => {
            Meant::Festival {
                name: "माघे संक्रान्ति".to_owned(),
            }
        }
        "नेप्से कति छ" | "nepse kati cha" => Meant::Shows(AssistantLook::Nepse),
        "आजको मौसम कस्तो छ" | "aaja mausam kasto cha" => {
            Meant::Shows(AssistantLook::Weather {
                asked: None,
                place: None,
                on: None,
            })
        }
        // Misheard: only a guess.
        "आज कति गति हो" => {
            return Ok(Understood::Perhaps(Meant::Day { date: today }));
        }
        "बिजुलीको बिल कति आयो" | "bijuli ko bill kati aayo" => {
            Meant::Bill {
                bill: Some(AssistantBill::Electricity),
            }
        }
        // Two meanings too close to pick between.
        "बिल खोल" | "bill khola" => {
            return Ok(Understood::Unsure(vec![
                open("/bills"),
                Meant::Bill { bill: None },
            ]));
        }
        "भोलि बेलुका ५ बजे आमालाई फोन गर्नु छ" => {
            call_mother(today, "आमालाई फोन")?
        }
        "bholi 5 baje aama lai phone garnu xa" => call_mother(today, "aama lai phone")?,
        "आमालाई फोन चार दिन पछि सार" => {
            put_off("आमालाई फोन")
        }
        "aama lai phone 4 din pachi sara" => put_off("aama lai phone"),
        "आमालाई फोन हटाऊ" | "aama lai phone hatau" => Meant::RemovePlan {
            title: "aama lai phone".to_owned(),
            on: None,
        },
        "आमालाई फोन गरिसकेँ" | "aama lai phone garisake" => {
            Meant::TickPlan {
                title: "aama lai phone".to_owned(),
                on: None,
            }
        }
        "नोटमा लेख दूध किन्ने" | "note ma lekha dudh kinne" => {
            Meant::AddNote {
                text: "दूध किन्ने".to_owned(),
                to: None,
            }
        }
        "दुई गिलास पानी पिएँ" | "2 glass pani piye" => {
            Meant::LogWater { glasses: 2 }
        }
        "घरभाडा तिरेँ" | "ghar bhada tire" => Meant::PayBill {
            service: "rent".to_owned(),
            title: None,
        },
        "नबिल" | "nabil" => {
            return Ok(Understood::Unsure(vec![open("/bazar"), open("/news")]));
        }
        _ => {
            return Ok(a_number(&request)
                .or_else(|| a_setting(&request))
                .or_else(|| a_deed(&request))
                .map_or(Understood::Unclear, Understood::Act));
        }
    };
    Ok(Understood::Act(meant))
}

fn a_number(request: &str) -> Option<Meant> {
    Some(match request {
        "मेरो नागरिकता नम्बर दुई सय दुई हो" | "mero nagarikta number dui saya dui ho" => {
            Meant::SaveNumber {
                label: "नागरिकता नम्बर".to_owned(),
                number: "202".to_owned(),
                check: true,
            }
        }
        "ghar ko wifi password himal@2083 ho rakha" => Meant::SaveNumber {
            label: "ghar ko wifi password".to_owned(),
            number: "himal@2083".to_owned(),
            check: false,
        },
        "mero nagarikta number kati ho" => Meant::SeeNumber {
            document: AssistantDocument::Citizenship,
            person: None,
            said: String::new(),
        },
        "wifi password k ho" => Meant::SeeNumber {
            document: AssistantDocument::Custom,
            person: None,
            said: "wifi password k ho".to_owned(),
        },
        _ => return None,
    })
}

fn a_deed(request: &str) -> Option<Meant> {
    let play = |station: Option<&str>| Meant::PlayRadio {
        station: station.map(str::to_owned),
        said: request.to_owned(),
    };
    let volume = |volume| Meant::Do(AssistantDeed::RadioVolume { volume });
    let watch = |action| Meant::Do(AssistantDeed::Stopwatch { action });
    Some(match request {
        "radio bajau" | "रेडियो बजाऊ" => play(None),
        "radio kantipur bajau" | "रेडियो कान्तिपुर बजाऊ" => {
            play(Some("Radio Kantipur"))
        }
        "annapurna fm bajau" => play(Some("Annapurna")),
        "radio banda gara" | "रेडियो बन्द गर" => {
            Meant::Do(AssistantDeed::StopRadio)
        }
        "radio ko volume badhau" => volume(AssistantVolume::Up),
        "radio ko volume ghatau" => volume(AssistantVolume::Down),
        "stopwatch suru gara" => watch(AssistantWatch::Start),
        "stopwatch rok" => watch(AssistantWatch::Pause),
        "stopwatch reset gara" => Meant::ResetStopwatch,
        "nabil 500 bhanda tala jhare khabar gara" => Meant::PriceAlert {
            item: "NABIL".to_owned(),
            direction: AlertDirection::Below,
            price: 500.0,
            check: false,
        },
        "sun 300000 pugyo bhane khabar gara" => Meant::PriceAlert {
            item: "gold".to_owned(),
            direction: AlertDirection::Above,
            price: 300_000.0,
            check: true,
        },
        _ => return None,
    })
}

fn a_setting(request: &str) -> Option<Meant> {
    let set = |name, to| vec![Wanted::Set { name, to }];
    let theme = |choice: &str| {
        set(
            AssistantSettingName::Theme,
            AssistantValue::Choice {
                choice: choice.to_owned(),
            },
        )
    };
    let hour = |hour| PlanTime { hour, minute: 0 };
    let (page, wanted) = match request {
        "dark theme lai light ma change gara" | "थिम लाइट बनाऊ" => {
            ("general", theme("light"))
        }
        "theme dark banau" | "थिम डार्क बनाऊ" => ("general", theme("dark")),
        "make my working hours from 9 to 5" | "काम गर्ने समय ९ देखि ५ बनाऊ" => {
            (
                "focus",
                set(
                    AssistantSettingName::WorkHours,
                    AssistantValue::Hours {
                        from: hour(9),
                        to: hour(17),
                    },
                ),
            )
        }
        "radio lai tala ko tab ma rakha" | "रेडियो तलको ट्याबमा राख" => {
            (
                "modules",
                vec![Wanted::Tab {
                    route: "/radio".to_owned(),
                    on_bar: true,
                }],
            )
        }
        "star mesh rashi" | "मेरो राशि मेष राख" => (
            "general",
            set(
                AssistantSettingName::Rashi,
                AssistantValue::Sign {
                    sign: RashiSign::Mesh,
                },
            ),
        ),
        "remove nabil from my watchlist" => (
            "general",
            vec![Wanted::Pin {
                list: AssistantList::Shares,
                item: "NABIL".to_owned(),
                pin: false,
            }],
        ),
        "aaja ko page bata sun chandi hatau" => (
            "modules",
            [
                AssistantSettingName::GoldCard,
                AssistantSettingName::SilverCard,
            ]
            .into_iter()
            .flat_map(|name| set(name, AssistantValue::Switch { on: false }))
            .collect(),
        ),
        _ => return None,
    };
    Some(Meant::ChangeSetting {
        wanted,
        check: false,
        page: format!("/settings?tab={page}"),
    })
}

impl Hearing for StandIn {
    fn hear(&self, ends: &Ends, now: &dyn Fn(AssistantMicrophone)) -> Result<Heard> {
        // Moves like a voice, and then like someone who has finished, for a
        // look at the window.
        const LOOK: Duration = Duration::from_millis(80);
        const PAUSE: f32 = 16.0;
        let next = SPOKEN[NEXT.load(Ordering::Relaxed) % SPOKEN.len()];
        let words: Vec<&str> = next.unwrap_or_default().split(' ').collect();
        let steps = LISTENS.as_millis() / LOOK.as_millis();
        let mut end = None;
        for step in 0..steps {
            let left = (steps - step) as f32;
            let pause = next.map_or(0.0, |_| (1.0 - left / PAUSE).max(0.0));
            let moving = 0.5 + 0.45 * (step as f32 * 0.9).sin() * (step as f32 * 0.23).cos();
            now(AssistantMicrophone::Hears {
                loudness: if next.is_some() && pause == 0.0 {
                    moving
                } else {
                    0.0
                },
                voice: next.is_some() && step > 2,
                pause,
            });
            let said = usize::try_from(step / 7).unwrap_or(0).min(words.len());
            if next.is_some() && step % 7 == 0 && said > 0 {
                now(AssistantMicrophone::Words {
                    text: words[..said].join(" "),
                });
            }
            end = ends.wait(LOOK);
            if end.is_some() {
                break;
            }
        }
        if end == Some(End::Cancel) {
            return Ok(AssistantHeard::Cancelled.into());
        }
        now(AssistantMicrophone::Closed);
        let turn = NEXT.fetch_add(1, Ordering::Relaxed) % SPOKEN.len();
        let words = SPOKEN[turn].map(|text| AssistantHeard::Words {
            text: text.to_owned(),
        });
        Ok(words.unwrap_or(AssistantHeard::Nothing).into())
    }
}

fn open(route: &str) -> Meant {
    Meant::OpenScreen {
        route: route.to_owned(),
        asked: true,
    }
}

fn put_off(title: &str) -> Meant {
    Meant::MovePlan {
        title: title.to_owned(),
        // The time only counts beside another one.
        put: Put::on(MoveTo::By(Length::Days(4)), PlanTime { hour: 0, minute: 0 }),
    }
}

/// Tomorrow at five in the evening.
fn call_mother(today: NepaliDate, title: &str) -> Result<Meant> {
    let tomorrow = gregorian_date_from(today)
        .ok()
        .and_then(|day| day.checked_add_days(Days::new(1)))
        .and_then(|day| nepali_date_from(day).ok())
        .ok_or("No tomorrow in the calendar.")?;
    Ok(Meant::SavePlan {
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
        check: Vec::new(),
        or_put: None,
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

    fn asked(request: &str) -> Understood {
        StandIn
            .understand(&Request {
                text: request,
                today: TODAY,
                time: PlanTime { hour: 9, minute: 0 },
                plans: &[],
            })
            .unwrap()
            .parts
            .remove(0)
            .understood
    }

    #[test]
    fn a_plan_comes_with_its_day_worked_out() {
        let Understood::Act(Meant::SavePlan { plan, .. }) =
            asked("भोलि बेलुका ५ बजे आमालाई फोन गर्नु छ")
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
        assert_eq!(asked("आज कति गते"), Understood::Unclear);
        assert_eq!(asked(""), Understood::Unclear);
    }

    #[test]
    fn everything_it_hears_it_also_understands() {
        for spoken in SPOKEN.into_iter().flatten() {
            assert_ne!(asked(spoken), Understood::Unclear, "{spoken}");
        }
    }

    #[test]
    fn a_cancelled_request_is_not_heard() {
        let ends = Ends::default();
        ends.end(End::Cancel);
        let heard = StandIn.hear(&ends, &|_| {}).unwrap();
        assert_eq!(heard.came_to, AssistantHeard::Cancelled);
    }
}
