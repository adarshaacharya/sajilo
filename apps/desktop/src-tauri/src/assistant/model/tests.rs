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
    assert!(!model.server.is_running());
    assert_eq!(ask(&model), Ok(Understood::Beyond));
    assert_eq!(ask(&model), Ok(Understood::Beyond));
    assert_eq!(times_started(&folder), 1);
    model.rest();
    assert!(!model.server.is_running());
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
    assert!(!model.server.is_running());
    assert_eq!(ask(&model), Ok(Understood::Beyond));
}

#[test]
fn one_that_does_not_start_says_so() {
    let folder = folder();
    let refused = ask(&model("won't start", &folder)).unwrap_err();
    assert!(refused.contains("didn't start"), "{refused}");

    let nowhere = server::llama("/no/such/program".into(), "/no/such/model".into());
    let model = Model::new(nowhere, PATIENCE, ANSWERING).unwrap();
    assert!(ask(&model).unwrap_err().contains("couldn't be started"));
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
    assert!(!model.server.is_running());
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
    while model.server.is_running() {
        assert!(begun.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(ask(&model), Ok(Understood::Beyond), "and starts again");
    assert_eq!(times_started(&folder), 2);
}
