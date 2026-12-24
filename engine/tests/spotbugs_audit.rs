//! `--spotbugs-audit-classes` over `fixtures/spotbugs-audit`, whose class files in `spotbugs-audit-classes` were built
//! with `javac --release 17 -d spotbugs-audit-classes shelf/*.java` from the same sources: no class was rewritten, so
//! the engine must name none. The shapes are subclasses of JDK maps that name a member type they inherit (`Entry`
//! is `java.util.Map.Entry`, not the package-private `LinkedHashMap.Entry` or `TreeMap.Entry`), overrides that javac
//! gives bridge methods, a package-private member class a subclass of the same package does inherit, anonymous classes
//! in a chain of calls (javac numbers the last call's first) or in arguments that wait for the type arguments of the
//! called method (`Waiting.java`, whose field names say the order), and a class `bridge-method-injector` marked after the
//! compile (`Bridged.class` alone was built with that annotation on it).
use std::path::{Path, PathBuf};
use std::process::Command;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

#[test]
fn classes_that_name_inherited_member_types_or_get_bridge_methods_match_their_class_files() {
    let out = std::env::temp_dir().join(format!("nitpicker-engine-spotbugs-audit-{}.json", std::process::id()));
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["--format", "legacy"])
        .arg(fixtures().join("spotbugs-audit"))
        .args(["--rules", "_SpotBugs", "--spotbugs-audit-classes"])
        .arg(fixtures().join("spotbugs-audit-classes"))
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_file(&out);
    let rewritten: Vec<String> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == "_Rewritten")
        .map(|finding| finding["message"].as_str().expect("message").to_string())
        .collect();
    assert_eq!(rewritten, Vec::<String>::new());
}
