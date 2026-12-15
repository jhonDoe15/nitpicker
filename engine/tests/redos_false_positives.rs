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
    std::fs::write(dir.join("e").join("Shapes.java"), source).expect("write");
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

const SHAPES: &str = r#"package e;

import java.util.regex.Pattern;

class Shapes {
  static final Pattern PATHS = Pattern.compile("^([a-z]{1,8}(?:-[0-9]+)?/)+[A-Z]+$");
  static final String COLONS = "^[A-F]+(?::[A-F]+)*$";
  static final String DOTTED = "^([a-z.]+\\.)+[a-z]+$";
  static final String WORDS = "^(q[0-9a-z]*)+$";

  boolean colonList(String text) { return text.matches(COLONS); }
  boolean entities(String text) { return text.matches("^(#[0-9]+;)*[0-9]+$"); }
  boolean javaOnly(String text) { return text.matches("([\\p{Alpha}x]+\\.)+"); }

  boolean plainKey(String key) { return key.matches(DOTTED); }
  boolean shortKey(String key) { return key != null && key.length() <= 240 && key.matches(DOTTED); }
  boolean either(String key) { return key.length() > 240 || !key.matches(DOTTED); }
  boolean longCap(String key) { return key.length() <= 100000 && key.matches(DOTTED); }
  boolean otherText(String key, String label) { return label.length() <= 80 && key.matches(DOTTED); }

  void named(String word) {
    if (word.getBytes().length > 80) {
      fail();
    } else if (!word.matches(WORDS)) {
      fail();
    }
  }

  boolean guarded(String word) {
    if (word.length() > 200) {
      return false;
    }
    return word.matches(WORDS);
  }

  boolean unguarded(String word) {
    if (word.length() > 200) {
      fail();
    }
    return word.matches(WORDS);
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
  boolean emojiEscape(String s) { return s.matches("^([a-z]+\\uD83C\\uDF35?)*[a-z]+$"); }
  boolean emoji(String s) { return s.matches("^([a-z]+🌵?)*[a-z]+$"); }
  boolean shadow() { if (kept == null) { String kept = ""; } return kept.length() <= 10 && kept.matches(DOTTED); }
  boolean mirrored(String key) { return 200 >= key.length() && key.matches(DOTTED); }
  boolean below(String key) { return key.length() < 100 && key.matches(DOTTED); }
  boolean equalLength(String key) { return key.length() == 5 && key.matches(DOTTED); }
  boolean equalMirrored(String key) { return 5 == key.length() && key.matches(DOTTED); }
  boolean any(java.util.List<String> keys) { return keys.stream().anyMatch(w -> w.length() <= 80 && w.matches(DOTTED)); }
  boolean anyLoose(java.util.List<String> keys) { return keys.stream().anyMatch(w -> w.matches(DOTTED)); }
  boolean nullOrLong(String key) {
    if (key == null || key.length() > 80) return false;
    return key.matches(DOTTED);
  }
  boolean each(java.util.List<String> keys) { for (String k : keys) { if (k.length() <= 80 && k.matches(DOTTED)) return true; } return false; }
  boolean local(int n) { String m = Integer.toOctalString(n); return m.length() <= 80 && m.matches(DOTTED); }
  boolean notLong(String key) { return !(key.length() > 80) && key.matches(DOTTED); }
  boolean inside(String key) { if (key.length() <= 80) { return key.matches(DOTTED); } return false; }
  boolean variableCap(String key, int max) { return key.length() <= max && key.matches(DOTTED); }
  boolean chars(String key) { return key.toCharArray().length <= 80 && key.matches(DOTTED); }
  boolean laterLocal(String other) { if (kept.length() > 80) return false; String kept = other; return kept.matches(DOTTED); }
  boolean innerLocal(String other) { if (kept.length() <= 80) { String kept = other; return kept.matches(DOTTED); } return false; }
  boolean laterLoop(java.util.List<String> all) { if (kept.length() > 80) return false; for (String kept : all) { if (kept.matches(DOTTED)) return true; } return false; }
  boolean abRuns(String s) { return s.matches("^((ab)+)*(ab)+$"); }
  boolean cells(String s) { return s.matches("^((?:[a-z][0-9])+)*(?:[a-z][0-9])+$"); }
  boolean starred(String s) { return s.matches("^((ab)*)+$"); }
  boolean dots(String s) { return s.matches("^(([a-z]+\\.)+)+$"); }
  boolean dashes(String s) { return s.matches("^(?:(?:-[a-z]+)+)+$"); }
  static final Pattern LOOSE = Pattern.compile("(#[0-9]+;)*[0-9]+");
  static final Pattern TAILED = Pattern.compile("(#[0-9]+;)*[0-9]+$");
  static final Pattern HEADED = Pattern.compile("^(#[0-9]+;)*[0-9]+$");
  boolean tryBoth(String s) { return LOOSE.matcher(s).find() || HEADED.matcher(s).find(); }
  boolean wrappedRun(String s) { return s.matches("^(?:(?:ab)+)(?:ab)+(?:#[0-9]+;)*$"); }
  boolean wrappedOptional(String s) { return s.matches("^(?:(?:ab)+)?(?:ab)+$"); }
  boolean optionalPair(String s) { return s.matches("^(?:(?:;[a]?[a]?c*)+x)+$"); }
  boolean countedInLoop(String s) { return s.matches("^(?:(?:[a-f]{1,9}_?)+:)+[A-F]+$"); }
  boolean nullableBody(String s) { return s.matches("^(?:(?:(?:ab)?(?:ab)?)+;)+$"); }
  boolean lazyPair(String s) { return s.matches("^(?:(?:ab)?(?:ab)?)+?$"); }
  boolean starOptional(String s) { return s.matches("^(?:(?:(?:[a]*)?b)+;)+$"); }
  boolean optionalOptional(String s) { return s.matches("^(?:(?:(?:[a]?)?b)+;)+$"); }
  boolean plainOptional(String s) { return s.matches("^(?:(?:(?:a?)?b)+;)+$"); }
  boolean emptyChoice(String s) { return s.matches("^(?:(?:(?:|)b)+;)+$"); }
  static final Pattern DIGIT_RUNS = Pattern.compile("^(?:(?:(?:[a-z]*)?[0-9])+;)+");
  boolean openEnded(String s) { return s.matches("^(?:(?:(?:[a]*)?b)+;)+"); }
  boolean yOptional(String s) { return s.matches("^(?:(?:x(?:y?)?)+z)+$"); }
  boolean xEmptyChoice(String s) { return s.matches("^(?:(?:x(?:|))+z)+$"); }
  boolean xOptionalChoice(String s) { return s.matches("^(?:(?:x(?:y?|))+z)+$"); }
  boolean xEmptyOptional(String s) { return s.matches("^(?:(?:x(?:)?)+z)+$"); }
  boolean singleLevel(String s) { return s.matches("^(?:x(?:y?)?)+$"); }
  boolean xStarOptional(String s) { return s.matches("^(?:(?:x(?:y*)?)+z)+$"); }
  boolean nestedPlus(String s) { return s.matches("^(?:(?:x+)+z)+$"); }
  boolean optionalTail(String s) { return s.matches("^(?:(?:xy?)+z)+$"); }

  void fail() {}
}
"#;

#[test]
fn separator_delimited_repetitions_are_not_reported_but_ambiguous_ones_are() {
    let found = redos(SHAPES, &[]);
    let lines: Vec<u64> = found.iter().map(|(line, _)| *line).collect();
    assert!(![11, 12, 90, 111].iter().any(|line| lines.contains(line)), "{found:?}");
    assert!([6, 13, 15, 53, 58, 59, 60, 61, 62, 83, 84, 85, 86, 87, 88, 89, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110].iter().all(|line| lines.contains(line)), "{found:?}");
}

#[test]
fn a_small_length_cap_before_the_match_lowers_the_priority_only_for_that_text() {
    let found = redos(SHAPES, &[]);
    let capped = [16, 17, 24, 33, 64, 65, 68, 72, 74, 75, 76, 77];
    let uncapped = [15, 18, 19, 40, 44, 45, 51, 54, 55, 56, 57, 63, 66, 67, 69, 78, 79, 80, 81, 82];
    for (line, priority) in capped.iter().map(|line| (*line, 3)).chain(uncapped.iter().map(|line| (*line, 2))) {
        assert!(found.contains(&(line, priority)), "line {line} at {priority}: {found:?}");
    }
    assert!(!found.contains(&(57, 3)), "the capped call hides the uncapped one beside it: {found:?}");
}

#[test]
fn spotbugs_exact_keeps_findsecbugs_verdicts_and_priority() {
    let found = redos(SHAPES, &["--spotbugs-exact"]);
    assert!([6, 11, 12, 15, 16, 24, 33, 53, 58, 59, 60, 61, 62, 83, 84, 85, 86, 87, 88, 89, 90, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111].iter().all(|line| found.contains(&(*line, 2))), "{found:?}");
}
