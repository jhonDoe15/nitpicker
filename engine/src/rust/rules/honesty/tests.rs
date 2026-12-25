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

const NOT_TOO_SHORT: &str = r#"
use std::thread::sleep;
#[test]
fn only_the_clock_moves() {
    let stamps = Stamps::default();
    sleep(STEP);
    std::fs::write(&path, "longer").unwrap();
    assert_eq!(stamps.of(&path), 6);
}
#[test]
fn nothing_has_happened() {
    let child = session(&inbox);
    sleep(STEP);
    assert!(!inbox.join("a.json").exists() && !inbox.join("b.json").exists());
    finish(&inbox, child);
    assert_eq!(answer(&inbox), "done");
}
#[test]
fn nothing_was_sent() {
    let (sender, receiver) = channel();
    let calls = Arc::new(AtomicUsize::new(0));
    let seen: Arc<Mutex<Vec<Row>>> = Arc::new(Mutex::new(Vec::new()));
    start(sender, calls.clone(), seen.clone());
    sleep(STEP);
    assert!(receiver.try_recv().is_err());
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(seen.lock().unwrap().is_empty());
}
fn poll() {
    loop {
        sleep(STEP);
        if ready() { return; }
    }
}
#[test]
fn a_helper_that_polls() {
    start();
    poll();
    assert!(path.exists());
}
"#;

const TOO_SHORT: &str = r#"
use std::thread::sleep;
fn settle() {
    sleep(STEP);
}
#[test]
fn a_watcher_sees_the_file() {
    let watcher = Watcher::spawn(&folder);
    sleep(STEP);
    std::fs::write(&path, "longer").unwrap();
    assert_eq!(watcher.seen(), 1);
}
#[test]
fn the_queue_is_worked_off() {
    queue.lock().unwrap().push(job);
    sleep(STEP);
    assert!(queue.lock().unwrap().is_empty());
}
#[test]
fn both_kinds() {
    start();
    sleep(STEP);
    assert!(!failed.exists());
    assert_eq!(done.load(Ordering::SeqCst), 3);
}
#[test]
fn through_a_helper() {
    start();
    settle();
    assert!(path.exists());
}
#[test]
fn the_worker_has_stopped() {
    worker.stop();
    sleep(STEP);
    assert!(!worker.is_running());
}
#[test]
fn a_value_is_read_first() {
    start();
    sleep(STEP);
    let answer = read();
    assert_eq!(answer, 3);
}
#[test]
fn the_jobs_given_at_the_start_are_done() {
    let queue = Arc::new(Mutex::new(vec![job]));
    let running = AtomicBool::new(true);
    let pending = pool_with_jobs(3);
    start(&queue, &running);
    sleep(STEP);
    assert!(queue.lock().unwrap().is_empty());
    sleep(STEP);
    assert!(!running.load(Ordering::SeqCst));
    sleep(STEP);
    assert_eq!(pending.len(), 0);
}
#[test]
fn the_file_was_there() {
    let daemon = Daemon::start(dir.path());
    let pid = dir.path().join("pid");
    assert!(pid.exists());
    daemon.signal_stop();
    sleep(STEP);
    assert!(!pid.exists());
}
#[test]
fn the_count_goes_back() {
    let active = Arc::new(AtomicUsize::new(0));
    active.fetch_add(1, Ordering::SeqCst);
    start(active.clone());
    sleep(STEP);
    assert_eq!(active.load(Ordering::SeqCst), 0);
}
#[test]
fn the_lock_is_swept() {
    make_lock(&lock);
    let sweeper = Sweeper::start();
    sleep(STEP);
    assert!(!lock.exists());
}
#[test]
fn a_value_is_read_before_the_next_wait() {
    start();
    sleep(STEP);
    let first = read();
    sleep(STEP);
    assert_eq!(first, 3);
}
"#;

#[test]
fn a_wait_that_cannot_be_too_short_is_left_alone() {
    let found = lines(&SleepBeforeAssertion, "src/a.rs", NOT_TOO_SHORT);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(
        lines(&SleepBeforeAssertion, "src/a.rs", TOO_SHORT),
        [9, 16, 22, 29, 35, 41, 51, 53, 55, 64, 72, 79, 85, 87]
    );
}
