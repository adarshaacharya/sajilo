use crate::assistant::meant::Understood;
use std::path::PathBuf;
use std::time::Instant;

use sajilo_core::NepaliDate;
use sajilo_core::planner::PlanTime;

use super::pretend::{program, times_started};
use super::*;

fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
    std::fs::create_dir(&folder).unwrap();
    folder
}

fn model(how: &'static str, folder: &std::path::Path) -> Model {
    let patience = Patience {
        starting: Duration::from_secs(20),
        quiet: Duration::from_secs(60),
    };
    Model::new(program(how, folder), patience, Duration::from_secs(2)).unwrap()
}

fn ask(model: &Model) -> Result<Understood> {
    let mut made = model.understand(&Request {
        text: "namaste",
        today: NepaliDate::new(2083, 9, 14),
        time: PlanTime { hour: 9, minute: 0 },
        plans: &[],
    })?;
    Ok(made.parts.remove(0).understood)
}

#[test]
fn it_starts_with_the_first_question_and_stays_for_the_next() {
    let folder = folder();
    let model = model("works", &folder);
    assert!(!model.brain().unwrap().server.is_running());
    assert_eq!(ask(&model), Ok(Understood::Beyond));
    assert_eq!(ask(&model), Ok(Understood::Beyond));
    assert_eq!(times_started(&folder), 1);
    model.rest();
    assert!(!model.brain().unwrap().server.is_running());
}

#[test]
fn questions_at_the_same_moment_start_one() {
    let folder = folder();
    let model = model("works", &folder);
    model.wake();
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| assert_eq!(ask(&model), Ok(Understood::Beyond)));
        }
    });
    assert_eq!(times_started(&folder), 1);
}

#[test]
fn it_is_left_alone_only_once_nobody_asks() {
    let folder = folder();
    let model = model("works", &folder);
    let brain = model.brain().unwrap();
    let quiet = Duration::from_millis(300);
    assert!(!brain.left_alone(quiet), "it doesn't run yet");
    ask(&model).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..5 {
                std::thread::sleep(Duration::from_millis(100));
                ask(&model).unwrap();
            }
        });
        let since = Instant::now();
        assert!(brain.left_alone(quiet));
        assert!(since.elapsed() > Duration::from_millis(500));
    });
}

#[test]
fn a_crash_in_the_middle_of_a_question_is_not_noticed() {
    let folder = folder();
    assert_eq!(ask(&model("crashes once", &folder)), Ok(Understood::Beyond));
    assert_eq!(times_started(&folder), 2);
}

#[test]
fn one_that_always_crashes_is_given_up_on() {
    let folder = folder();
    let model = model("always crashes", &folder);
    assert!(ask(&model).is_err());
    assert_eq!(
        times_started(&folder),
        2,
        "one more try, not one after another"
    );
}

#[test]
fn one_that_hangs_is_stopped_and_the_next_question_gets_another() {
    let folder = folder();
    let model = model("hangs once", &folder);
    let begun = Instant::now();
    assert!(ask(&model).unwrap_err().contains("too long"));
    assert!(begun.elapsed() < Duration::from_secs(20));
    assert!(!model.brain().unwrap().server.is_running());
    assert_eq!(ask(&model), Ok(Understood::Beyond));
}

#[test]
fn one_that_does_not_start_says_so() {
    let folder = folder();
    let refused = ask(&model("won't start", &folder)).unwrap_err();
    assert!(refused.contains("didn't start"), "{refused}");

    let nowhere = server::llama(
        "/no/such/program".into(),
        &Files {
            model: "/no/such/model".into(),
            ..Files::default()
        },
        None,
    );
    let model = Model::new(nowhere, PATIENCE, ANSWERING).unwrap();
    assert!(ask(&model).unwrap_err().contains("couldn't be started"));
}

/// Without the letters it is started as ever: each list keeps its room, and
/// nothing else changes how the model answers.
#[test]
fn writing_english_letters_has_a_place_beside_the_lists() {
    let mut files = Files {
        model: "model".into(),
        trained: Some("trained".into()),
        ..Files::default()
    };
    let started = |files: &Files| -> String {
        let command = server::llama("server".into(), files, None)(1, "key");
        let args: Vec<_> = command
            .get_args()
            .map(|arg| arg.to_string_lossy())
            .collect();
        args.join(" ")
    };
    let before = started(&files);
    assert!(before.contains("-c 16384 -np 2 "), "{before}");
    assert!(before.ends_with("--lora trained"), "{before}");
    files.letters = Some("letters".into());
    let with = started(&files);
    assert!(with.contains("-c 24576 -np 3 "), "{with}");
    assert!(with.ends_with("--lora trained --lora letters"), "{with}");
}

/// Together they take more memory than many computers have to spare.
#[test]
fn the_model_is_out_of_memory_while_someone_speaks() {
    let folder = folder();
    let model = model("works", &folder);
    ask(&model).unwrap();
    let server = Arc::clone(&model.brain().unwrap().server);
    std::thread::scope(|scope| {
        let typed = model.without_the_model(|| {
            assert!(!server.is_running());
            let typed = scope.spawn(|| ask(&model));
            std::thread::sleep(Duration::from_millis(500));
            assert!(!server.is_running(), "a question waits for it");
            typed
        });
        assert_eq!(typed.join().unwrap(), Ok(Understood::Beyond));
    });
    assert!(server.is_running());
    assert_eq!(times_started(&folder), 2);
}

#[test]
fn speaking_ends_a_model_that_is_still_starting() {
    let folder = folder();
    let model = model("never ready", &folder);
    std::thread::scope(|scope| {
        let asking = scope.spawn(|| ask(&model));
        while times_started(&folder) == 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        let begun = Instant::now();
        model.without_the_model(|| {
            assert!(begun.elapsed() < Duration::from_secs(5));
            assert!(asking.join().unwrap().is_err());
        });
    });
    assert_eq!(times_started(&folder), 1);
}

#[test]
fn speaking_ends_the_question_before_it() {
    let folder = folder();
    let model = model("hangs once", &folder);
    let server = Arc::clone(&model.brain().unwrap().server);
    std::thread::scope(|scope| {
        let asking = scope.spawn(|| ask(&model));
        while !server.is_running() {
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(200));
        model.without_the_model(|| {
            assert!(asking.join().unwrap().unwrap_err().contains("spoken"));
        });
    });
    assert_eq!(times_started(&folder), 1, "nobody wants its answer now");
    assert_eq!(ask(&model), Ok(Understood::Beyond));
}

#[test]
fn closing_sajilo_does_not_wait_for_one_still_starting() {
    let folder = folder();
    let model = model("never ready", &folder);
    std::thread::scope(|scope| {
        let asking = scope.spawn(|| ask(&model));
        while times_started(&folder) == 0 {
            std::thread::sleep(Duration::from_millis(20));
        }
        let begun = Instant::now();
        model.rest();
        assert!(begun.elapsed() < Duration::from_secs(5));
        assert!(asking.join().unwrap().is_err());
    });
    assert!(!model.brain().unwrap().server.is_running());
}

#[test]
fn it_stops_when_nothing_was_asked_for_a_while() {
    let folder = folder();
    let patience = Patience {
        starting: Duration::from_secs(20),
        quiet: Duration::from_millis(400),
    };
    let model = Model::new(program("works", &folder), patience, ANSWERING).unwrap();
    ask(&model).unwrap();
    let begun = Instant::now();
    while model.brain().unwrap().server.is_running() {
        assert!(begun.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(ask(&model), Ok(Understood::Beyond), "and starts again");
    assert_eq!(times_started(&folder), 2);
}

/// What comes of trying one that behaves as `new` in place of one that behaves
/// as `old`.
fn tried(new: &'static str, old: Option<&'static str>, stop: super::Stop) -> Tried {
    let brain = |how| {
        let patience = Patience {
            starting: Duration::from_secs(20),
            quiet: Duration::from_secs(60),
        };
        let words = Words::built_in().unwrap();
        let asker = Asker::new(words, false, Duration::from_secs(2)).unwrap();
        Brain::new(program(how, &folder()), asker, patience, Arc::default())
    };
    let new = brain(new);
    let tried = better(&new, old.map(brain), stop);
    assert!(!new.server.is_running());
    tried
}

#[test]
fn a_new_model_has_to_answer_rightly_before_it_is_used() {
    let go_on = || false;
    let good = "answers rightly";
    assert_eq!(tried(good, Some(good), &go_on), Tried::Works);
    // It runs, and is no use.
    assert!(
        matches!(tried("works", Some(good), &go_on), Tried::Fails(why) if why.contains("day_info"))
    );
    // It doesn't run, on a computer where the old one does.
    for how in ["won't start", "always crashes", "hangs"] {
        assert!(
            matches!(tried(how, Some(good), &go_on), Tried::Fails(_)),
            "{how}"
        );
    }
    // Nothing runs just now, so that says nothing about the new one.
    assert_eq!(
        tried("won't start", Some("won't start"), &go_on),
        Tried::Later
    );
    assert_eq!(tried("won't start", None, &go_on), Tried::Later);
}

#[test]
fn trying_a_new_model_ends_when_the_window_opens() {
    let begun = Instant::now();
    let opened = move || begun.elapsed() > Duration::from_millis(500);
    assert_eq!(
        tried("never ready", Some("answers rightly"), &opened),
        Tried::Later
    );
    assert!(begun.elapsed() < Duration::from_secs(10));
}
