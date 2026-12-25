//! UnicodeEscape on a file cut off inside an escape: the scan ends, and earlier escapes are still reported.
use std::process::Command;
use std::time::{Duration, Instant};

const DEADLINE: Duration = Duration::from_secs(120);

fn escape_rows(name: &str, source: &str) -> Vec<(u64, u64)> {
    let folder = format!("nitpicker-engine-escape-{}-{name}", std::process::id());
    let dir = std::env::temp_dir().join(folder);
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("Cut.java"), source).expect("source");
    let out = dir.join("out.json");
    let mut command = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    command.arg(&dir).args(["--rules", "_ErrorProne", "--out"]).arg(&out);
    let mut engine = command.spawn().expect("engine runs");
    let started = Instant::now();
    let status = loop {
        if let Some(status) = engine.try_wait().expect("engine state") {
            break status;
        }
        if started.elapsed() > DEADLINE {
            let _ = engine.kill();
            panic!("the run over {source:?} did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(status.success(), "{source:?}");
    let written = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&written).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "UnicodeEscape")
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["column"].as_u64().expect("column"),
            )
        })
        .collect()
}

#[test]
fn a_file_that_ends_inside_an_escape_is_read_to_its_end() {
    for (name, end) in [
        ("one", "\\u"),
        ("two", "\\uu"),
        ("digit", "\\u0"),
        ("digits", "\\u004"),
        ("slash", "\\"),
    ] {
        let source = format!("class Cut {{}} // \\u0041\n// {end}");
        assert_eq!(escape_rows(name, &source), vec![(1, 22)], "{source:?}");
    }
}
