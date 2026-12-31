//! Class files left over from an earlier build can give a class or an interface itself as a supertype: `Base.class` and
//! `Top.class` of `fixtures/spring-arch-stale/classes` come from `After.java`, the rest from `Before.java`. The run has
//! to end.
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn stale_class_files_with_a_supertype_cycle_end() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let out = std::env::temp_dir().join(format!(
        "nitpicker-engine-spring-arch-stale-{}.json",
        std::process::id()
    ));
    let mut run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("spring-arch")
        .arg(&out)
        .arg(fixtures.join("spring-arch-stale").join("classes"))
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
            panic!("spring-arch did not end on stale class files");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success());
    let _ = std::fs::remove_file(&out);
}
