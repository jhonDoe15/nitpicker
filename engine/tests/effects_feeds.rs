//! Query results that feed later queries double the ways a value can be followed back with each step.
//! `fixtures/effects/classes/feeds` is `fixtures/effects/src/feeds` compiled with `javac -g -proc:none --release 21`
//! against `stubs`.
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn results_that_feed_each_other_are_followed_quickly() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/effects/classes");
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("effects-feeds");
    std::fs::create_dir_all(&folder).expect("work folder");
    let (input, output) = (folder.join("input.txt"), folder.join("effects.json"));
    let text = format!(
        "main {}\nclasspath {}\n",
        root.join("feeds").display(),
        root.join("stubs").display()
    );
    std::fs::write(&input, text).expect("input");
    let _ = std::fs::remove_file(&output);
    let start = Instant::now();
    let mut run = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args([
            "effects",
            "--input",
            input.to_str().expect("path"),
            "--output",
            output.to_str().expect("path"),
        ])
        .spawn()
        .expect("engine runs");
    while run.try_wait().expect("wait").is_none() {
        if start.elapsed() > Duration::from_secs(60) {
            let _ = run.kill();
            panic!("the engine was still running after a minute");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let report = std::fs::read_to_string(&output).expect("report");
    assert!(report.contains("Feeds.resultsFeedResults"), "{report}");
}
