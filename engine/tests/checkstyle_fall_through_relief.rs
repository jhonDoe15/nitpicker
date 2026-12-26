//! Checkstyle's FallThrough relief comment is matched without regard to case, so `// FALL THROUGH` and
//! `// Fall through` both excuse a fall-through. This is a known difference from Checkstyle, which matches the
//! lowercase form only. A comment that does not name a fall-through still reports, and so does one that denies it
//! (`// NOT fall through`), uses the idiom `fall through the cracks` or holds the words inside others
//! (`Waterfall through`), which Checkstyle takes as a relief (#4602).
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

fn fall_through_lines(name: &str, source: &str) -> Vec<u64> {
    let name = format!("nitpicker-engine-fall-through-relief-{name}-{}", std::process::id());
    let root: PathBuf = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("e")).expect("dir");
    std::fs::write(root.join("e/T.java"), source).expect("write");
    let out = root.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "Checkstyle", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    let text = std::fs::read_to_string(&out);
    let _ = std::fs::remove_dir_all(&root);
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&text.expect("report")).expect("json");
    let mut lines: Vec<u64> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["message"] == "Fall through from previous branch of the switch statement.")
        .map(|finding| finding["line"].as_u64().expect("line"))
        .collect();
    lines.sort_unstable();
    lines
}

#[test]
fn relief_comment_matches_in_any_case() {
    assert_eq!(fall_through_lines("case", SOURCE), vec![15]);
}

/// The comments of `comments` that do not excuse the fall-through in front of them.
fn reported<'c>(name: &str, comments: &[&'c str]) -> Vec<&'c str> {
    let cases: String = comments
        .iter()
        .enumerate()
        .map(|(index, comment)| format!("            case {index}: size += 1; {comment}\n"))
        .collect();
    let source = format!(
        "package e;\n\nclass T {{\n    int f(int key, int size) {{\n        switch (key) {{\n{cases}            default: size = 0;\n        }}\n        return size;\n    }}\n}}\n"
    );
    let first_next_case = 7;
    fall_through_lines(name, &source)
        .into_iter()
        .map(|line| comments[usize::try_from(line).expect("line") - first_next_case])
        .collect()
}

#[test]
fn usual_relief_comments_count() {
    let comments = [
        "// fall through",
        "// fallthru",
        "// falls through",
        "// falls-through",
        "/* fallthrough */",
        "/* $FALL-THROUGH$ */",
        "//$FALL-THROUGH$",
        "// FALLTHROUGH_INTENDED",
        "// intentional fall-through to the next case",
        "// Don't break, fall through",
        "// no break: fall through",
        "// no, fall through",
        "// fallthroughs are intended",
        "// does not return; falls through",
        "// not done yet, so fall through",
    ];
    assert_eq!(reported("usual", &comments), Vec::<&str>::new());
}

#[test]
fn denied_and_unrelated_comments_report() {
    let comments = [
        "// NOT fall through",
        "// do not fall through",
        "// must never fall through",
        "// this doesn't fall through",
        "// should not be a fall through",
        "// no fallthrough",
        "// not a fall-through",
        "// Nothing will fall through the cracks",
        "/* Waterfall through the pipe */",
        "// shallow thru",
    ];
    assert_eq!(reported("denied", &comments), comments);
}
