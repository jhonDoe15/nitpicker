//! Regression tests for SF_SWITCH_NO_DEFAULT line-gap parity with SpotBugs 4.9.8's
//! `SwitchFallthrough.foundSwitchNoDefault` (issue #2727).
use std::process::Command;

fn spotbugs_switch_findings(source: &str, name: &str) -> Vec<(String, u64, String)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-tail-switches-{name}-{}-{run}", std::process::id()));
    let pkg = dir.join("p");
    std::fs::create_dir_all(&pkg).expect("temp fixture dir");
    std::fs::write(pkg.join("L.java"), source).expect("write fixture");
    let out = dir.join("report.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"].as_str() == Some("SF_SWITCH_NO_DEFAULT"))
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect()
}

#[test]
fn constructor_field_initializer_more_than_five_lines_above_skips_sf_switch_no_default() {
    // Exact layout from tail_starts4/p/L.java (issue #2727):
    // line 3 has `Thread m = new Thread();`, line 10 has `public L(float a) { switch (a > 0 ? 1 : 2) { case 1: m.start(); } }`.
    // javac inlines the field initializer at PC 4 before the switch bytecode; SpotBugs' foundSwitchNoDefault
    // computes diff = 10 - 3 = 7 > 5 and skips SF_SWITCH_NO_DEFAULT.
    let source = "\
package p;
public class L {
  Thread m = new Thread();
  public L() { for (;;) { m.start(); break; } }
  public L(int a) { while (true) { m.start(); break; } }
  public L(long a) { do { m.start(); } while (false); }
  public L(char a) { for (int i=0;i<2;i++) { m.start(); } }
  public L(byte a) { while (a>0) { m.start(); a--; } }
  public L(short a) { if (a>0) { m.start(); } else { return; } }
  public L(float a) { switch (a > 0 ? 1 : 2) { case 1: m.start(); } }
}
";
    let findings = spotbugs_switch_findings(source, "ctor_gap_gt_5");
    assert!(
        findings.is_empty(),
        "expected no SF_SWITCH_NO_DEFAULT, got {findings:?}"
    );
}

#[test]
fn constructor_field_initializer_within_five_lines_still_reports() {
    // Line 3 initializer, line 8 constructor -> diff = 8 - 3 = 5 (not > 5) -> reports.
    let source = "\
package p;
public class L {
  Thread m = new Thread();
  public L() {}
  public L(int a) {}
  public L(long a) {}
  public L(char a) {}
  public L(float a) { switch (a > 0 ? 1 : 2) { case 1: m.start(); } }
}
";
    let findings = spotbugs_switch_findings(source, "ctor_gap_eq_5");
    assert_eq!(findings.len(), 1, "expected 1 SF_SWITCH_NO_DEFAULT, got {findings:?}");
    assert_eq!(findings[0].1, 8);
}

#[test]
fn delegating_constructor_does_not_inline_field_initializer() {
    // `this()` constructor does not inline field initializers; `this()` is on line 10, switch on line 11 (diff = 1 <= 5).
    let source = "\
package p;
public class L {
  Thread m = new Thread();
  public L() {}
  public L(int a) {}
  public L(long a) {}
  public L(char a) {}
  public L(byte a) {}
  public L(float a) {
    this();
    switch (a > 0 ? 1 : 2) { case 1: m.start(); }
  }
}
";
    let findings = spotbugs_switch_findings(source, "ctor_delegating");
    assert_eq!(findings.len(), 1, "expected 1 SF_SWITCH_NO_DEFAULT, got {findings:?}");
    assert_eq!(findings[0].1, 11);
}

#[test]
fn method_switch_on_conditional_without_preceding_statement_reports() {
    // In a regular method with no preceding bytecode line, SpotBugs leaves prev = Integer.MIN_VALUE,
    // so startLine - prev overflows to negative (<= 5) and SF_SWITCH_NO_DEFAULT is reported.
    let source = "\
package p;
public class L {
  Thread m = new Thread();
  void f(float a) {
    switch (a > 0 ? 1 : 2) { case 1: m.start(); }
  }
}
";
    let findings = spotbugs_switch_findings(source, "method_no_prev");
    assert_eq!(findings.len(), 1, "expected 1 SF_SWITCH_NO_DEFAULT, got {findings:?}");
    assert_eq!(findings[0].1, 5);
}

#[test]
fn method_with_statement_more_than_five_lines_above_skips() {
    let source = "\
package p;
public class L {
  Thread m = new Thread();
  void f(int a) {
    int x = a;






    switch (x) { case 1: m.start(); }
  }
}
";
    let findings = spotbugs_switch_findings(source, "method_gap_gt_5");
    assert!(
        findings.is_empty(),
        "expected no SF_SWITCH_NO_DEFAULT, got {findings:?}"
    );
}

#[test]
fn method_with_uninitialized_local_more_than_five_lines_above_still_reports() {
    // `int x;` emits no bytecode, so there is no preceding LineNumberTable entry.
    let source = "\
package p;
public class L {
  Thread m = new Thread();
  void f(int a) {
    int x;






    switch (a) { case 1: m.start(); }
  }
}
";
    let findings = spotbugs_switch_findings(source, "method_uninit_local");
    assert_eq!(findings.len(), 1, "expected 1 SF_SWITCH_NO_DEFAULT, got {findings:?}");
    assert_eq!(findings[0].1, 12);
}
