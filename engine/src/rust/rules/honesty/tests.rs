use super::assertion::TestWithoutAssertion;
use super::sleep::SleepBeforeAssertion;
use crate::rust::rules::lines;

const UNASSERTED: &str = r#"
fn verify_all(value: u8) {
    assert_eq!(value, 1);
}
fn run() {
    verify_all(parse("a"));
}
fn quiet() {
    parse("a");
}
#[test]
fn silent_call() {
    parse("a");
}
#[tokio::test]
async fn silent_helper() {
    quiet();
}
#[test]
fn through_a_helper() {
    run();
}
#[test]
fn returns() -> Result<(), E> {
    parse("a")?;
    Ok(())
}
#[test]
#[should_panic]
fn panics() {
    parse("");
}
#[test]
fn unwraps() {
    parse("a").unwrap();
}
#[test]
fn shared_helper() {
    common::round_trip("a");
}
#[test]
fn only_matches() {
    matches!(parse("a"), Parsed::One);
}
#[test]
fn own_macro() {
    round_trip!(parse("a"));
}
#[tokio::test]
async fn waits_for_it() {
    let done = start();
    done.await;
}
#[test]
#[ignore]
fn ignored() {
    parse("a");
}
"#;

const CHECKS: &str = r#"
mod cases;
fn round_trip(text: &str) {
    assert!(parse(text).is_some());
}
fn require_send<T: Send>() {}
#[test]
fn by_path() {
    values().map(Result::unwrap);
}
#[test]
fn by_value() {
    ["a"].into_iter().for_each(round_trip);
}
#[test]
fn indexes() {
    let _ = parse("a")["present"];
}
#[test]
fn compiles() {
    require_send::<Parsed>();
}
#[test]
fn typed() {
    let _f: fn(&str) -> Parsed = parse;
}
#[test]
fn elsewhere() {
    cases::run(1);
}
"#;

#[test]
fn accepts_a_test_that_fails_another_way() {
    assert_eq!(lines(&TestWithoutAssertion, "src/a.rs", CHECKS), Vec::<usize>::new());
}

#[test]
fn reports_a_test_that_cannot_fail() {
    assert_eq!(lines(&TestWithoutAssertion, "src/a.rs", UNASSERTED), vec![12, 16, 42]);
}

const SLEEPS: &str = r#"
use std::thread;
use std::time::Duration;
#[test]
fn waits() {
    thread::sleep(Duration::from_millis(5));
    assert!(done());
}
#[tokio::test]
async fn polls() {
    while !done() {
        tokio::time::sleep(STEP).await;
    }
    let slow = async { tokio::time::sleep(STEP).await };
    spawn(move || thread::sleep(STEP));
    assert!(done());
}
#[test]
fn nothing_after() {
    assert!(ready());
    thread::sleep(STEP);
}
"#;

#[test]
fn reports_a_sleep_before_an_assertion() {
    assert_eq!(lines(&SleepBeforeAssertion, "src/a.rs", SLEEPS), vec![6]);
    let kept = "
use tokio::time::{pause, sleep, timeout};
#[tokio::test]
async fn deadline() {
    let limit = sleep(LONG);
    assert!(timeout(STEP, sleep(LONG)).await.is_err());
    assert!(done());
}
#[tokio::test]
async fn paused() {
    pause();
    sleep(STEP).await;
    assert!(done());
}
#[test]
fn expires() {
    let start = now();
    std::thread::sleep(STEP);
    assert!(start.elapsed() >= STEP);
}
";
    assert_eq!(lines(&SleepBeforeAssertion, "src/a.rs", kept), Vec::<usize>::new());
    let paused = SLEEPS.replace("#[tokio::test]", "#[tokio::test(start_paused = true)]");
    assert_eq!(lines(&SleepBeforeAssertion, "src/a.rs", &paused), Vec::<usize>::new());
}
