//! REDOS hardened against the false positives of #4047, departing from SpotBugs on purpose (see "Known differences
//! from SpotBugs" in the engine README): each shape no longer reported, or reported at a lower priority, sits next to
//! the uncapped nested repetition that still is.
use std::process::Command;

/// The REDOS findings of one file, as (line, priority).
fn redos(source: &str, flags: &[&str]) -> Vec<(u64, u64)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-redos-false-positives-{run}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("e")).expect("dir");
    std::fs::write(dir.join("e").join("Hosts.java"), source).expect("write");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--out"])
        .arg(&out)
        .args(flags)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let findings = report["findings"].as_array().expect("findings").iter().filter(|finding| finding["rule"] == "REDOS");
    let mut found: Vec<(u64, u64)> = findings.map(|finding| (finding["line"].as_u64().expect("line"), finding["priority"].as_u64().expect("priority"))).collect();
    found.sort_unstable();
    found
}

const HOSTS: &str = r#"package e;

import java.util.regex.Pattern;

class Hosts {
  static final Pattern LABELS = Pattern.compile("^([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\\.)+[a-z]{2,}$");
  static final String RELEASE = "[0-9]+\\.[0-9]+(?:\\.[0-9]+)?";
  static final String DOTTED = "^([a-z.]+\\.)+[a-z]+$";
  static final String WORDS = "^([a-z_]+)*[a-z_.]+$";

  boolean release(String text) { return text.matches(RELEASE); }
  boolean suffix(String text) { return text.matches("^([a-z]+\\.)*[a-z]+$"); }
  boolean javaOnly(String text) { return text.matches("([\\p{Alpha}x]+\\.)+"); }

  boolean plainKey(String key) { return key.matches(DOTTED); }
  boolean shortKey(String key) { return key != null && key.length() <= 240 && key.matches(DOTTED); }
  boolean either(String key) { return key.length() > 240 || !key.matches(DOTTED); }
  boolean longCap(String key) { return key.length() <= 100000 && key.matches(DOTTED); }
  boolean otherText(String key, String label) { return label.length() <= 80 && key.matches(DOTTED); }

  void named(String name) {
    if (name.getBytes().length > 80) {
      fail();
    } else if (!name.matches(WORDS)) {
      fail();
    }
  }

  boolean guarded(String name) {
    if (name.length() > 200) {
      return false;
    }
    return name.matches(WORDS);
  }

  boolean unguarded(String name) {
    if (name.length() > 200) {
      fail();
    }
    return name.matches(WORDS);
  }

  String kept;
  boolean field() { return kept.length() <= 240 && kept.matches(DOTTED); }
  boolean thisField() { return this.kept.length() <= 240 && this.kept.matches(DOTTED); }
  boolean reassigned(String key, String other) {
    if (key.length() > 200) {
      return false;
    }
    key = other;
    return key.matches(DOTTED);
  }
  boolean flagged(String text) { return text.matches("(?i)([a-z]+[A-Z]+)+"); }
  boolean bits(String key) { return key.length() > 240 | !key.matches(DOTTED); }
  boolean same(String key) { return key.length() > 240 == key.matches(DOTTED); }
  boolean other(String key) { return key.length() > 240 ^ key.matches(DOTTED); }
  boolean pair(String a, String b) { return a.length() <= 10 && a.matches(DOTTED) || b.matches(DOTTED); }
  boolean octal(String s) { return s.matches("^([a-z]+\\0056?)+$"); }
  boolean braced(String s) { return s.matches("^([a-z]+\\x{2E}?)+$"); }
  boolean bracket(String s) { return s.matches("^([]a-z]+)+$"); }

  void fail() {}
}
"#;

#[test]
fn separator_delimited_repetitions_are_not_reported_but_ambiguous_ones_are() {
    let found = redos(HOSTS, &[]);
    let lines: Vec<u64> = found.iter().map(|(line, _)| *line).collect();
    assert!(![6, 11, 12].iter().any(|line| lines.contains(line)), "{found:?}");
    assert!([13, 15, 53, 58, 59, 60].iter().all(|line| lines.contains(line)), "{found:?}");
}

#[test]
fn a_small_length_cap_before_the_match_lowers_the_priority_only_for_that_text() {
    let found = redos(HOSTS, &[]);
    for (line, priority) in [(15, 2), (16, 3), (17, 3), (18, 2), (19, 2), (24, 3), (33, 3), (40, 2), (44, 2), (45, 2), (51, 2), (54, 2), (55, 2), (56, 2), (57, 2)] {
        assert!(found.contains(&(line, priority)), "line {line} at {priority}: {found:?}");
    }
    assert!(!found.contains(&(57, 3)), "the capped call hides the uncapped one beside it: {found:?}");
}

#[test]
fn spotbugs_exact_keeps_findsecbugs_verdicts_and_priority() {
    let found = redos(HOSTS, &["--spotbugs-exact"]);
    assert!([6, 11, 12, 15, 16, 24, 33, 53, 58, 59, 60].iter().all(|line| found.contains(&(*line, 2))), "{found:?}");
}
