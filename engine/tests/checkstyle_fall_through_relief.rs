//! Checkstyle's FallThrough relief comment is matched without regard to case, so `// FALL THROUGH` and
//! `// Fall through` both excuse a fall-through. This is a known difference from Checkstyle, which matches the
//! lowercase form only. A comment that does not name a fall-through still reports.
use std::path::PathBuf;
use std::process::Command;

const SOURCE: &str = "package e;

class T {
    int f(int key, int size) {
        switch (key) {
            case 1:
                size += 1;
            // FALL THROUGH
            case 2:
                size += 2;
            // Fall through
            case 3:
                size += 3;
            // keep going
            case 4:
                size += 4;
                break;
            default:
                size = 0;
        }
        return size;
    }
}
";

fn fall_through_lines() -> Vec<u64> {
    let name = format!("nitpicker-engine-fall-through-relief-{}", std::process::id());
    let root: PathBuf = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("e")).expect("dir");
    std::fs::write(root.join("e/T.java"), SOURCE).expect("write");
    let out = root.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "Checkstyle", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let text = std::fs::read_to_string(&out).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    let _ = std::fs::remove_dir_all(&root);
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["message"] == "Fall through from previous branch of the switch statement.")
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort();
    lines
}

#[test]
fn relief_comment_matches_in_any_case() {
    assert_eq!(fall_through_lines(), vec![15]);
}
