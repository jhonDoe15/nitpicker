//! IncompatibleModifiers lists the modifiers of the annotation's `value` element first, then those of `modifier`,
//! whatever order the two elements are written in.
use std::process::Command;

const ANNOTATIONS: &str = "tests/fixtures/errorprone/com/google/errorprone/annotations";

fn messages(source: &str) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-incompatible-order-{}", std::process::id()));
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let annotations = dir.join("com/google/errorprone/annotations");
    std::fs::create_dir_all(&annotations).expect("folder");
    for stub in ["IncompatibleModifiers.java", "Modifier.java"] {
        std::fs::copy(root.join(ANNOTATIONS).join(stub), annotations.join(stub)).expect("stub");
    }
    std::fs::write(dir.join("Cases.java"), source).expect("source");
    let out = dir.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&dir)
        .args(["--rules", "_ErrorProne", "--out"])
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
        .filter(|finding| finding["rule"] == "IncompatibleModifiers")
        .map(|finding| finding["message"].as_str().expect("message").to_string())
        .collect()
}

const SOURCE: &str = "package p;
import static com.google.errorprone.annotations.Modifier.FINAL;
import static com.google.errorprone.annotations.Modifier.PUBLIC;
import com.google.errorprone.annotations.IncompatibleModifiers;

class Cases {
  @IncompatibleModifiers(modifier = FINAL, value = PUBLIC)
  @interface ModifierWrittenFirst {}

  @ModifierWrittenFirst
  public final int field = 0;
}
";

#[test]
fn value_modifiers_come_before_modifier_ones_even_when_written_after() {
    let rows = messages(SOURCE);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(
        rows[0].contains("the following modifiers: [public, final]"),
        "{}",
        rows[0]
    );
}
