use super::*;

fn day(day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
}

/// A folder of its own, removed at the end.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!("sajilo-sharing-{}", Uuid::new_v4())))
    }

    fn outbox(&self) -> Outbox {
        Outbox::open(self.0.clone())
    }

    fn clips(&self) -> usize {
        let files = fs::read_dir(&self.0).into_iter().flatten().flatten();
        files
            .filter(|file| file.path().extension().is_some_and(|end| end == "ogg"))
            .count()
    }

    fn holds(&self, text: &str) -> bool {
        fs::read_to_string(self.0.join(NOTE)).is_ok_and(|note| note.contains(text))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn turn(text: &str, actions: &[&str]) -> Turn {
    Turn {
        actions: actions.iter().map(|&action| action.to_owned()).collect(),
        answered: true,
        ..Turn::new(text.to_owned(), Vec::new())
    }
}

fn spoken(text: &str, actions: &[&str]) -> Turn {
    turn(text, actions).said_aloud(Some(vec![0.5; 100]))
}

#[allow(clippy::unnecessary_wraps)] // as the one that makes real files
fn as_file(sound: &[f32]) -> Option<Vec<u8>> {
    Some(vec![7; sound.len()])
}

const WEATHER: &str = "aaja ko mausam";

fn with(folder: &Folder, turns: impl IntoIterator<Item = Turn>) -> Outbox {
    let mut outbox = folder.outbox();
    for turn in turns {
        outbox.add(turn, day(20), as_file);
    }
    outbox
}

#[test]
fn a_private_question_is_never_written_down() {
    let folder = Folder::new();
    let named = Turn {
        names: vec!["Zorvek".to_owned()],
        ..spoken("zorvek ko mausam", &["get_weather"])
    };
    with(
        &folder,
        [
            spoken("bholi 5 baje phone garnu", &["add_plan"]),
            spoken("sita ko rashifal", &["get_rashifal"]),
            spoken(WEATHER, &["get_weather", "add_note"]),
            spoken("malai nidra lagyo", &[]),
            named,
        ],
    );
    assert!(!folder.0.exists());
}

#[test]
fn a_clip_is_kept_only_for_words_that_are_all_there() {
    let folder = Folder::new();
    with(
        &folder,
        [
            turn(WEATHER, &["get_weather"]),
            spoken("zxqvtu ko mausam", &["get_weather"]),
            spoken("aaja k khane", &[]),
        ],
    );
    assert!(folder.holds("[?] ko mausam") && folder.holds("aaja k khane"));
    assert!(!folder.holds("zxqvtu"));
    assert_eq!(folder.clips(), 0);
    with(&folder, [spoken(WEATHER, &["get_weather"])]);
    assert_eq!(folder.clips(), 1);
}

#[test]
fn one_batch_goes_a_day_and_is_gone_from_here_once_it_arrived() {
    let folder = Folder::new();
    let mut outbox = with(
        &folder,
        [
            turn(WEATHER, &["get_weather"]),
            spoken("bholi ko mausam", &["get_weather"]),
        ],
    );
    let ready = outbox.batch(day(20)).unwrap();
    assert_eq!(ready.questions.len(), 2);
    outbox.batch_was(&ready.batch, Said::Taken, day(20));
    assert!(!folder.holds("mausam"));

    let (clip, sound) = outbox.clip(day(20)).unwrap();
    assert_eq!(
        clip.belongs_to,
        format!("{}/{}/1", ready.sender, ready.batch)
    );
    assert_eq!(sound.len(), 100);
    outbox.clip_was(&clip, Said::Taken, day(20));
    assert_eq!((outbox.clip(day(20)), folder.clips()), (None, 0));

    outbox.add(turn(WEATHER, &["get_weather"]), day(20), as_file);
    assert_eq!(outbox.batch(day(20)), None);
    let next = folder.outbox().batch(day(21)).unwrap();
    assert_eq!(next.sender, ready.sender);
    assert_ne!(next.batch, ready.batch);
}

#[test]
fn the_sender_is_made_with_the_first_batch_and_kept_when_all_is_thrown_away() {
    let folder = Folder::new();
    let mut outbox = with(&folder, [turn(WEATHER, &["get_weather"])]);
    assert_eq!(outbox.sender(), None);
    let ready = outbox.batch(day(20)).unwrap();
    outbox.clear().unwrap();
    assert!(!folder.holds("mausam"));
    assert_eq!(folder.outbox().sender(), Some(&*ready.sender));
}

#[test]
fn a_batch_that_may_have_arrived_is_tried_again_as_it_was() {
    let folder = Folder::new();
    let mut outbox = with(&folder, [spoken(WEATHER, &["get_weather"])]);
    let first = outbox.batch(day(20)).unwrap();
    outbox.batch_was(&first.batch, Said::Later, day(20));
    outbox.add(turn("sun ko bhau", &["get_price"]), day(20), as_file);
    // Also after a restart, with more waiting by then.
    let mut outbox = folder.outbox();
    assert_eq!(outbox.batch(day(20)), Some(first));
    assert_eq!(folder.clips(), 1);
}

#[test]
fn a_full_server_is_left_alone_until_tomorrow() {
    let folder = Folder::new();
    let mut outbox = with(&folder, [turn(WEATHER, &["get_weather"])]);
    let ready = outbox.batch(day(20)).unwrap();
    outbox.batch_was(&ready.batch, Said::from(429), day(20));
    assert_eq!(outbox.batch(day(20)), None);
    assert_eq!(outbox.batch(day(21)), Some(ready));
}

#[test]
fn a_batch_waits_with_its_clips_until_the_server_is_there() {
    let folder = Folder::new();
    let mut outbox = with(&folder, [spoken(WEATHER, &["get_weather"])]);
    let ready = outbox.batch(day(20)).unwrap();
    outbox.batch_was(&ready.batch, Said::to_batch(404), day(20));
    assert_eq!((outbox.batch(day(20)), folder.clips()), (None, 1));
    // Also after a restart.
    let mut outbox = folder.outbox();
    assert_eq!(outbox.batch(day(21)), Some(ready));
    // But no longer than anything else.
    assert_eq!((outbox.batch(day(27)), folder.clips()), (None, 0));
}

#[test]
fn a_clip_without_its_question_is_thrown_away() {
    let folder = Folder::new();
    let mut outbox = with(&folder, [spoken(WEATHER, &["get_weather"])]);
    let ready = outbox.batch(day(20)).unwrap();
    outbox.batch_was(&ready.batch, Said::to_batch(204), day(20));
    let (clip, _) = outbox.clip(day(20)).unwrap();
    outbox.clip_was(&clip, Said::from(404), day(20));
    assert_eq!((outbox.clip(day(20)), folder.clips()), (None, 0));
}

#[test]
fn what_is_refused_is_thrown_away_with_its_clips() {
    let folder = Folder::new();
    let mut outbox = with(&folder, [spoken(WEATHER, &["get_weather"])]);
    let ready = outbox.batch(day(20)).unwrap();
    outbox.batch_was(&ready.batch, Said::to_batch(422), day(20));
    assert_eq!((outbox.clip(day(20)), folder.clips()), (None, 0));
    assert_eq!(outbox.batch(day(21)), None);
}

#[test]
fn nothing_waits_longer_than_a_week() {
    let folder = Folder::new();
    let mut outbox = with(&folder, [spoken(WEATHER, &["get_weather"])]);
    assert!(outbox.batch(day(26)).is_some());
    outbox.add(
        spoken("bholi ko mausam", &["get_weather"]),
        day(26),
        as_file,
    );
    let ready = outbox.batch(day(27)).unwrap();
    assert_eq!(ready.questions[0].question, "bholi ko mausam");
    assert_eq!((ready.questions.len(), folder.clips()), (1, 1));
    outbox.batch_was(&ready.batch, Said::Taken, day(27));
    // A clip of a batch that arrived doesn't either.
    outbox.batch(day(31));
    assert_eq!(folder.clips(), 1);
    outbox.batch(NaiveDate::from_ymd_opt(2027, 1, 2).unwrap());
    assert_eq!((outbox.clip(day(31)), folder.clips()), (None, 0));
}

#[test]
fn a_large_batch_is_split() {
    let folder = Folder::new();
    let many = std::iter::repeat_n(turn(WEATHER, &["get_weather"]), MOST_WAITING + 10);
    let mut outbox = with(&folder, many);
    let ready = outbox.batch(day(20)).unwrap();
    assert_eq!(ready.questions.len(), MOST_QUESTIONS);
    assert_eq!(outbox.note.waiting.len(), MOST_WAITING - MOST_QUESTIONS);
}

#[test]
fn questions_to_two_models_go_apart() {
    let folder = Folder::new();
    let to = |model: &str| turn(WEATHER, &["get_weather"]).to(model.to_owned());
    let mut outbox = with(&folder, [to("1.0"), to("1.0"), to("1.1")]);
    let first = outbox.batch(day(20)).unwrap();
    assert_eq!((first.model.as_str(), first.questions.len()), ("1.0", 2));
    outbox.batch_was(&first.batch, Said::Taken, day(20));
    let next = outbox.batch(day(21)).unwrap();
    assert_eq!((next.model.as_str(), next.questions.len()), ("1.1", 1));
}

#[test]
fn removing_the_assistant_empties_this_computer() {
    let folder = Folder::new();
    let mut outbox = with(&folder, [spoken(WEATHER, &["get_weather"])]);
    let ready = outbox.batch(day(20)).unwrap();
    outbox.add(
        spoken("bholi ko mausam", &["get_weather"]),
        day(20),
        as_file,
    );
    outbox.clear().unwrap();
    assert!(!folder.holds("mausam"));
    assert_eq!(folder.clips(), 0);
    // An answer to the batch that was on its way changes nothing.
    outbox.batch_was(&ready.batch, Said::Taken, day(20));
    assert_eq!(outbox.clip(day(20)), None);
}

#[test]
fn a_question_is_written_as_the_server_reads_it() {
    let asked = Asked {
        question: WEATHER.to_owned(),
        actions: vec!["get_weather".to_owned()],
        ending: Ending::Again,
        spoken: true,
    };
    assert_eq!(
        serde_json::to_value(asked).unwrap(),
        serde_json::json!({
            "question": "aaja ko mausam",
            "actions": ["get_weather"],
            "ending": "again",
            "spoken": true,
        })
    );
}

/// How the first request ended, once a second came to `next_action`.
fn ending_before(next: &str, next_action: &str) -> Ending {
    let mut turns = Turns::new();
    assert_eq!(
        turns.begin(Turn::new("aaja ko mausam kasto".into(), vec![])),
        None
    );
    assert_eq!(turns.came_to(vec!["get_rashifal".into()], false), None);
    assert_eq!(turns.begin(Turn::new(next.into(), vec![])), None);
    let before = turns.came_to(vec![next_action.into()], false).unwrap();
    before.ending
}

#[test]
fn the_same_in_other_words_is_told_from_a_new_question() {
    assert_eq!(
        ending_before("aaja mausam kasto cha", "get_weather"),
        Ending::Again
    );
    assert_eq!(
        ending_before("आज मौसम कस्तो छ", "get_weather"),
        Ending::Again
    );
    assert_eq!(
        ending_before("bholi ko mausam kasto", "get_rashifal"),
        Ending::None
    );
    assert_eq!(ending_before("nepse kati", "nepse_index"), Ending::None);
}

#[test]
fn a_change_is_saved_or_turned_down() {
    let ending = |then: &dyn Fn(&mut Turns)| {
        let mut turns = Turns::new();
        turns.begin(Turn::new("dark theme".into(), vec![]));
        turns.came_to(vec!["change_setting".into()], true);
        then(&mut turns);
        turns.close().pop().unwrap().ending
    };
    assert_eq!(ending(&|_| {}), Ending::Cancelled);
    assert_eq!(ending(&|turns| turns.end_as(Ending::Saved)), Ending::Saved);
}

#[test]
fn a_request_that_was_never_answered_is_nothing() {
    let mut turns = Turns::new();
    turns.begin(Turn::new(WEATHER.into(), vec![]));
    assert_eq!(turns.begin(Turn::new(WEATHER.into(), vec![])), None);
    assert_eq!(turns.close(), []);
}
