use serde_json::Value;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

static RUNS: AtomicUsize = AtomicUsize::new(0);

fn changing(source: &str) -> Vec<String> {
    let project = std::env::temp_dir().join(format!(
        "nitpicker-engine-rust-changing-{}-{}",
        std::process::id(),
        RUNS.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(project.join("src")).expect("folder");
    std::fs::write(project.join("src/lib.rs"), source).expect("source");
    let out = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["rust-reuse"])
        .arg(&project)
        .output()
        .expect("engine runs");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let report: Value = serde_json::from_slice(&out.stdout).expect("json");
    std::fs::remove_dir_all(&project).expect("clean up");
    report["nearDuplicateUnits"][0]["changing"]
        .as_array()
        .map(|names| {
            names
                .iter()
                .filter_map(|name| name.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_parameter_read_only_keeps_its_value() {
    assert!(changing("fn f(a: u32, b: &str) -> bool { let c = a; c > 1 && b == \"x\" }").is_empty());
}

#[test]
fn a_name_bound_twice_can_differ_between_reads() {
    assert_eq!(changing("fn f(a: u32) -> u32 { let a = a + 1; a }"), ["a"]);
}

#[test]
fn a_mutable_or_borrowed_value_can_change() {
    let source = "fn f(mut a: u32, b: &mut u32, c: S) -> u32 { let d = &mut c.field; a += *b; a }";
    assert_eq!(changing(source), ["a", "b", "c", "d"]);
}

#[test]
fn shared_values_with_interior_writes_can_change() {
    let source = "fn f(a: &Cell<u32>, b: &AtomicBool, c: *const u32, d: u32) -> u32 { d }";
    assert_eq!(changing(source), ["a", "b", "c"]);
}

#[test]
fn a_name_in_a_match_guard_is_not_bound_again() {
    let source = "fn f(n: u32, e: u32) -> u32 { match e { 1 if n > 2 => 1, _ => 0 } }";
    assert!(changing(source).is_empty());
}
