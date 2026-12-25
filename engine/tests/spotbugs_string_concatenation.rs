//! SBSC_USE_STRINGBUFFER_CONCATENATION depends on how javac compiles `+` for the target release: a `StringBuilder`
//! chain before Java 9 (constants count), one `invokedynamic` with constants folded from Java 9 on.
use std::process::Command;

const JAVA: &str = r#"package p;
public class A {
    String field = "";
    String plain(String[] xs) { String s = ""; for (String x : xs) { s += x; } return s; }
    String loopVar(int n) { String s = ""; int i = 0; while (i < n) { s = s + i; i++; } return s; }
    String character(String[] xs) { String s = ""; for (String x : xs) { s += 'c'; } return s; }
    String separated(String[] xs) { String s = ""; for (String x : xs) { s = s + x + "," + x; } return s; }
    String wrapped(String[] xs) { String s = ""; for (String x : xs) { s = "[" + s + "]"; } return s; }
    String prepended(String[] xs) { String s = ""; for (String x : xs) { s = x + s; } return s; }
    String concatCall(String[] xs) { String s = ""; for (String x : xs) { s = s.concat(x); } return s; }
    void onField(String[] xs) { for (String x : xs) { field += x; } }
    String once(String x) { String s = ""; s += x; return s; }
    String initOnly(String x) { String r = ""; for (String t = x; t.isEmpty(); ) { r = x; } return r; }
    String two(String[] xs) { String a = ""; String b = ""; for (String x : xs) {
        a += x;
        b += x;
    } return a + b; }
}
"#;

fn reported(level: &[&str]) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-spotbugs-sbsc-{}-{}",
        std::process::id(),
        level.join("")
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("A.java"), JAVA).expect("write java");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg("--spotbugs-only")
        .arg("SBSC_USE_STRINGBUFFER_CONCATENATION")
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact"])
        .args(level)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let mut found: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("SBSC_USE_STRINGBUFFER_CONCATENATION"))
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    found.sort();
    found
}

fn lines(found: &[(u64, String)]) -> Vec<u64> {
    found.iter().map(|(line, _)| *line).collect()
}

#[test]
fn indy_release_reports_only_concatenations_of_variables_at_the_first_local() {
    let found = reported(&["--release", "21"]);
    // plain (4), loopVar (5) and two (15, the first local); nothing with a constant operand.
    assert_eq!(lines(&found), [4, 5, 15]);
    assert_eq!(found[0].1, "p.A.plain(String[]) concatenates strings using + in a loop");
}

#[test]
fn string_builder_release_reports_constants_too_at_the_last_local() {
    let found = reported(&["--release", "8"]);
    // plain (4), loopVar (5), character (6), separated (7) and two (16, the last local).
    assert_eq!(lines(&found), [4, 5, 6, 7, 16]);
}

#[test]
fn source_level_decides_when_no_release_is_given() {
    assert_eq!(lines(&reported(&["--source", "1.8"])), [4, 5, 6, 7, 16]);
}
