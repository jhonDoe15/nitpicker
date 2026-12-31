//! Inputs that once kept the Spring architecture command from ending.
//!
//! Class files left over from an earlier build can give a class or an interface itself as a supertype: `Base.class`,
//! `Top.class` and `Lines.class` of `fixtures/spring-arch-stale/classes` come from `After.java`, the rest from
//! `Before.java`. `fixtures/spring-arch-endless/classes` holds the classes of `Endless.java` there: request bodies
//! that hold themselves and a deep class hierarchy that calls an inherited method.
use serde_json::Value;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

/// The report of the command on a folder of classes, which has to arrive within a minute.
fn report(classes: &str) -> Value {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-spring-arch-{classes}-{}.json",
        std::process::id()
    ));
    let mut run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("spring-arch")
        .arg(&out)
        .arg(fixtures.join(classes).join("classes"))
        .arg("")
        .arg("--classpath")
        .arg(fixtures.join("spring-arch-classes").join("stubs"))
        .spawn()
        .expect("engine runs");
    let started = Instant::now();
    let status = loop {
        if let Some(status) = run.try_wait().expect("engine status") {
            break status;
        }
        if started.elapsed() > Duration::from_secs(60) {
            run.kill().expect("stop the engine");
            panic!("spring-arch did not end on {classes}");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success());
    let report = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    report
}

#[test]
fn stale_class_files_with_a_supertype_cycle_end() {
    report("spring-arch-stale");
}

#[test]
fn classes_that_hold_or_extend_themselves_many_times_over_end() {
    let report = report("spring-arch-endless");
    let untyped: Vec<&str> = report["violations"]
        .as_array()
        .expect("violations")
        .iter()
        .filter_map(|row| row["detail"].as_str())
        .filter(|detail| detail.contains(":field:"))
        .collect();
    assert_eq!(untyped, ["Leaf.value:field:Trees.open"]);
}
