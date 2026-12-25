//! Regression test for a final field initialised with null being typed as the null type by SpotBugs (#2668).
use std::collections::BTreeSet;
use std::process::Command;

fn analyze(name: &str, source: &str) -> BTreeSet<(String, u64)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-spotbugs-tail-urls-{name}-{}", std::process::id()));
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
        .filter(|finding| finding["rule"].as_str().is_some_and(|rule| rule.starts_with("DMI_")))
        .map(|finding| {
            (
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
            )
        })
        .collect()
}

#[test]
fn final_field_initialised_with_null_is_not_tracked_as_url() {
    let source = "import java.net.URL;
import java.util.HashSet;
public class X {
    static final URL S2 = null;
    final URL f1 = null;
    static final URL S3 = null;
    boolean a() { return S2.equals(null); }
    int b() { return f1.hashCode(); }
    void c() { HashSet<URL> s = new HashSet<>(); s.contains(S2); s.add(f1); }
    int d() { return S3 == null ? 0 : 1; }
}
";
    let found = analyze("null", source);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn final_field_with_a_real_value_is_still_tracked_as_url() {
    let source = "import java.net.URL;
import java.util.HashSet;
public class X {
    final URL f1;
    X(URL u) { f1 = u; }
    int b() { return f1.hashCode(); }
    void c() { HashSet<URL> s = new HashSet<>(); s.add(f1); }
}
";
    let found = analyze("real", source);
    assert!(
        found.contains(&("DMI_BLOCKING_METHODS_ON_URL".to_string(), 6)),
        "{found:?}"
    );
    assert!(found.contains(&("DMI_COLLECTION_OF_URLS".to_string(), 7)), "{found:?}");
}
