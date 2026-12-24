use super::shared_path::SharedTempPath;
use crate::rust::rules::lines;

const SHARED: &str = r##"use std::path::Path;
fn shipped() -> std::path::PathBuf {
    Path::new("rules").join("all.json")
}
fn run(rule: &str, rules: &Path) {
    let tag = rules.file_stem().and_then(|stem| stem.to_str()).unwrap_or("rules");
    let name = format!("report-{rule}-{tag}-{}.json", std::process::id());
    let out = std::env::temp_dir().join(name);
    std::fs::write(&out, "x").unwrap();
    std::fs::remove_file(&out).ok();
}
fn lines_of(rule: &str) {
    run(rule, &shipped());
}
#[test]
fn first() {
    lines_of("inline");
}
#[test]
fn second() {
    run("inline", &shipped());
}
fn folder() {
    let dir = std::env::temp_dir().join(format!("gaps-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
}
#[test]
fn third() {
    folder();
}
#[tokio::test]
async fn fourth() {
    folder();
}
"##;

const APART: &str = r##"use std::sync::atomic::{AtomicUsize, Ordering};
static RUNS: AtomicUsize = AtomicUsize::new(0);
fn counted(rule: &str) {
    let run = RUNS.fetch_add(1, Ordering::Relaxed);
    let out = std::env::temp_dir().join(format!("a-{rule}-{}-{run}", std::process::id()));
    std::fs::remove_file(&out).ok();
}
fn by_case(case: &str) {
    let out = std::env::temp_dir().join(format!("b-{case}-{}", std::process::id()));
    std::fs::remove_file(&out).ok();
}
fn read_only() {
    let out = std::env::temp_dir().join("c");
    std::fs::read(&out).ok();
}
fn guarded() {
    let _held = LOCK.lock().unwrap();
    let out = std::env::temp_dir().join("d");
    std::fs::remove_file(&out).ok();
}
fn unique() -> String {
    format!("{:?}", std::time::SystemTime::now())
}
fn named(name: &str) {
    let out = std::env::temp_dir().join(format!("e-{name}"));
    std::fs::remove_file(&out).ok();
}
fn once() -> &'static Path {
    DIR.get_or_init(|| {
        let dir = std::env::temp_dir().join("f");
        std::fs::remove_dir_all(&dir).ok();
        dir
    })
}
fn written_only() {
    let out = std::env::temp_dir().join("g");
    std::fs::write(&out, "x").unwrap();
}
struct Folder;
impl Folder {
    fn new(name: &str) {
        let dir = std::env::temp_dir().join(format!("h-{name}"));
        std::fs::remove_dir_all(&dir).ok();
    }
}
#[test]
fn first() {
    once();
    written_only();
    Folder::new("a");
    Other::new("a");
    counted("x");
    by_case("one");
    read_only();
    guarded();
    named(&unique());
}
#[test]
fn second() {
    once();
    written_only();
    Folder::new("b");
    Other::new("a");
    counted("x");
    by_case("two");
    read_only();
    guarded();
    named(&unique());
}
fn fixture(fx: &Fixture) {
    let out = fx.temp_dir().join("i");
    std::fs::remove_file(&out).ok();
}
fn suffix() -> String {
    format!("{}", next_id())
}
fn next_id() -> u64 {
    RUNS.fetch_add(1, Ordering::Relaxed)
}
fn numbered() {
    let out = std::env::temp_dir().join(suffix());
    std::fs::remove_file(&out).ok();
}
fn grown() {
    let mut name = String::new();
    name.push_str(&suffix());
    let out = std::env::temp_dir().join(name);
    std::fs::remove_file(&out).ok();
}
fn platform() {
    let out = std::env::temp_dir().join("j");
    std::fs::remove_file(&out).ok();
}
#[cfg(unix)]
#[test]
fn on_unix() {
    fixture(&FX);
    numbered();
    grown();
    platform();
}
#[cfg(windows)]
#[test]
fn on_windows() {
    fixture(&FX);
    numbered();
    grown();
    platform();
}
fn under_env() {
    let out = std::env::temp_dir().join("k");
    std::fs::remove_file(&out).ok();
}
#[test]
fn held_one() {
    let _env = env_setup();
    under_env();
}
#[serial_test::serial]
#[test]
fn held_two() {
    under_env();
}
#[test]
fn alone() {
    by_case("three");
    by_case("three");
}
"##;

#[test]
fn a_temp_path_two_tests_share_is_reported() {
    assert_eq!(lines(&SharedTempPath, "tests/a.rs", SHARED), [8, 24]);
}

#[test]
fn a_temp_path_of_its_own_is_silent() {
    assert!(lines(&SharedTempPath, "tests/a.rs", APART).is_empty());
}
