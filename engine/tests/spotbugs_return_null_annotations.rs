//! NP_BOOLEAN_RETURN_NULL and NP_OPTIONAL_RETURN_NULL stay silent for a `return null` that the method's
//! annotations, or those of a method it overrides, declare on purpose.
use std::collections::BTreeSet;
use std::process::Command;

type Row = (String, String, u64, String);

fn run_spotbugs(name: &str, files: &[(&str, &str)]) -> BTreeSet<Row> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("nitpicker-sb-return-null-{name}-{}-{run}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    for (rel, content) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent dir");
        }
        std::fs::write(&path, content).expect("write java file");
    }
    let out = dir.with_extension("json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_SpotBugs", "--spotbugs-exact", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success(), "engine failed for {name}");
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let _ = std::fs::remove_dir_all(&dir);
    let prefix = format!("{}/", dir.display());
    report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            let file = file.strip_prefix(&prefix).unwrap_or(file).to_string();
            let rule = finding["rule"].as_str().expect("rule").to_string();
            let line = finding["line"].as_u64().expect("line");
            let message = finding["message"].as_str().expect("message").to_string();
            (file, rule, line, message)
        })
        .collect()
}

fn return_null_findings(rows: &BTreeSet<Row>) -> BTreeSet<Row> {
    rows.iter()
        .filter(|row| row.1.ends_with("_RETURN_NULL"))
        .cloned()
        .collect()
}

#[test]
fn nullable_annotations_on_overridden_methods_and_maybe_nonnull_silence_return_null() {
    let src = r#"package p;
import java.util.Optional;
interface Api {
    @javax.annotation.Nullable Boolean jsr();
    @edu.umd.cs.findbugs.annotations.Nullable Optional<String> spot();
    @javax.annotation.Nonnull(when = javax.annotation.meta.When.MAYBE) Boolean maybe();
    @edu.umd.cs.findbugs.annotations.UnknownNullness Boolean unknown();
}
abstract class Base {
    @javax.annotation.Nonnull(when = javax.annotation.meta.When.UNKNOWN) abstract Boolean inherited();
}
public class Impl extends Base implements Api {
    public Boolean jsr() { return null; }
    public Optional<String> spot() { return null; }
    public Boolean maybe() { return null; }
    public Boolean unknown() { return null; }
    Boolean inherited() { return null; }
    @javax.annotation.Nonnull(when = javax.annotation.meta.When.NEVER) Boolean never() { return null; }
    @edu.umd.cs.findbugs.annotations.UnknownNullness Boolean own() { return null; }
}
"#;
    assert_eq!(
        return_null_findings(&run_spotbugs("silent", &[("p/Impl.java", src)])),
        BTreeSet::new()
    );
}

#[test]
fn plain_and_always_nonnull_methods_still_report_return_null() {
    let src = r#"package p;
interface Api {
    Boolean plain();
    @javax.annotation.Nonnull(when = javax.annotation.meta.When.ALWAYS) Boolean always();
}
public class Impl implements Api {
    public Boolean plain() { return null; }
    public Boolean always() { return null; }
}
"#;
    let found = return_null_findings(&run_spotbugs("loud", &[("p/Impl.java", src)]));
    let lines: BTreeSet<u64> = found.iter().map(|row| row.2).collect();
    assert_eq!(lines, BTreeSet::from([7, 8]));
}
