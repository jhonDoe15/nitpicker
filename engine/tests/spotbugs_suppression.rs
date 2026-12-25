//! `@SuppressFBWarnings` where the engine departs from a bug of SpotBugs 4.9.8. The behaviour it shares with SpotBugs
//! is in the `suppression_*` fixtures of `tests/spotbugs.rs`.
use std::process::Command;

/// Upstream bug: a `REGEX` value Java cannot compile makes the SpotBugs detector throw, and the finding is lost.
#[test]
fn a_regular_expression_that_does_not_compile_hides_nothing() {
    let case = std::env::temp_dir().join(format!("nitpicker-engine-suppression-{}", std::process::id()));
    std::fs::create_dir_all(&case).expect("case folder");
    let source = "import edu.umd.cs.findbugs.annotations.SuppressFBWarnings;\n\
        import edu.umd.cs.findbugs.annotations.SuppressMatchType;\n\
        @SuppressFBWarnings(value = \"(\", matchType = SuppressMatchType.REGEX)\n\
        public class Broken {\n    public Boolean made() {\n        return new Boolean(true);\n    }\n}\n";
    std::fs::write(case.join("Broken.java"), source).expect("source");
    let out = case.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&case)
        .args(["--rules", "DM_BOOLEAN_CTOR", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&case);
    let rules: Vec<&str> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter_map(|finding| finding["rule"].as_str())
        .collect();
    assert_eq!(rules, ["DM_BOOLEAN_CTOR"]);
}

#[test]
fn every_pattern_has_an_abbreviation_and_a_category() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/java/spotbugs");
    let patterns = std::fs::read_to_string(folder.join("patterns.txt")).expect("patterns");
    let names = std::fs::read_to_string(folder.join("suppression/names.txt")).expect("names");
    let named: Vec<&str> = names
        .lines()
        .filter(|line| line.split(' ').count() == 3)
        .filter_map(|line| line.split(' ').next())
        .collect();
    let missing: Vec<&str> = patterns
        .lines()
        .filter(|pattern| !pattern.is_empty() && !named.contains(pattern))
        .collect();
    assert!(missing.is_empty(), "add to suppression/names.txt: {missing:?}");
}
