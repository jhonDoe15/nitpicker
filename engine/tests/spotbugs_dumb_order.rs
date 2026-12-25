//! Regression test: a once-per-method DumbMethods finding is reported on the candidate javac emits first, as
//! SpotBugs does (#2667).
use std::collections::BTreeSet;
use std::process::Command;

fn analyze(name: &str, source: &str) -> BTreeSet<(String, u64)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-dumb-order-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    std::fs::write(dir.join("X.java"), source).expect("write source");
    let out = dir.join("out.json");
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
        .filter(|finding| finding["rule"].as_str().is_some_and(|rule| rule.starts_with("DM_")))
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
            )
        })
        .collect()
}

#[test]
fn for_update_is_emitted_after_the_body() {
    let source = "public class X {
    int order(String s, boolean c) {
        int t = 0;
        for (int i = 0; c; i += Integer.valueOf(s)) {
            t += Integer.valueOf(s);
        }
        return t;
    }
}
";
    let found = analyze("update", source);
    assert_eq!(
        found,
        BTreeSet::from([("DM_BOXED_PRIMITIVE_FOR_PARSING".to_string(), 5)]),
        "{found:?}"
    );
}

#[test]
fn finally_copy_is_emitted_before_the_catch_handlers() {
    let source = "public class X {
    String order(String s) {
        try {
            s.length();
        } catch (RuntimeException e) {
            return new String(s);
        } finally {
            s = new String(s);
        }
        return s;
    }
}
";
    let found = analyze("finally", source);
    assert_eq!(found, BTreeSet::from([("DM_STRING_CTOR".to_string(), 8)]), "{found:?}");
}
