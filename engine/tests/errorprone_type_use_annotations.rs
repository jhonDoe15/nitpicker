//! UnnecessarilyFullyQualified, MixedArrayDimensions and AnnotationPosition on type-use annotations, as Error Prone
//! 2.50.0 reports them.
use std::process::Command;

fn findings(source: &str, check: &str) -> Vec<(u64, String)> {
    static RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let run = RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-engine-type-use-{check}-{}-{run}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(dir.join("Annotated.java"), source).expect("source");
    for (path, targets) in [
        ("org/jspecify/annotations", "ElementType.TYPE_USE"),
        (
            "androidx/annotation",
            "{ElementType.METHOD, ElementType.PARAMETER, ElementType.FIELD}",
        ),
    ] {
        std::fs::create_dir_all(dir.join(path)).expect("stub folder");
        let package = path.replace('/', ".");
        for name in ["Nullable", "NonNull"] {
            let stub = format!(
                "package {package};\n\nimport java.lang.annotation.ElementType;\nimport java.lang.annotation.Target;\n\n@Target({targets})\npublic @interface {name} {{}}\n"
            );
            std::fs::write(dir.join(path).join(format!("{name}.java")), stub).expect("stub");
        }
    }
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
    let mut rows: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| finding["rule"] == check)
        .map(|finding| {
            (
                finding["line"].as_u64().expect("line"),
                finding["message"].as_str().expect("message").to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

const SOURCE: &str = "import java.util.List;
import org.jspecify.annotations.NonNull;
import org.jspecify.annotations.Nullable;

abstract class Annotated {
  java.util.@Nullable List<String> g;
  int w @Nullable [];
  String x @Nullable [];
  abstract int z() @Nullable [];
  abstract <T> @Nullable @Deprecated String s();
  abstract <T> @androidx.annotation.Nullable void aj();
  abstract java.lang.@Nullable String r();
}
";

#[test]
fn an_annotated_last_part_of_a_qualified_name_is_reported() {
    let rows = findings(SOURCE, "UnnecessarilyFullyQualified");
    assert_eq!(
        rows.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
        vec![6, 12],
        "{rows:?}"
    );
    assert!(rows[0].1.contains("java.util.List"), "{rows:?}");
    assert!(rows[0].1.contains("List<String> g;"), "{rows:?}");
}

#[test]
fn annotated_brackets_after_a_name_are_not_mixed_dimensions() {
    assert_eq!(findings(SOURCE, "MixedArrayDimensions"), vec![]);
}

#[test]
fn a_declaration_annotation_after_type_parameters_is_misplaced() {
    let rows = findings(SOURCE, "AnnotationPosition");
    assert_eq!(
        rows.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
        vec![10, 11],
        "{rows:?}"
    );
    assert!(
        rows[0].1.contains(
            "@Deprecated is not a TYPE_USE annotation, so should appear before any modifiers and after Javadocs"
        ),
        "{rows:?}"
    );
    assert!(rows[1].1.contains("@Nullable is not a TYPE_USE annotation"), "{rows:?}");
}

const PARAMETERS: &str = "import org.jspecify.annotations.NonNull;
import org.jspecify.annotations.Nullable;

class Outer {
  class In {
    In(@Nullable Outer Outer.this) {}
  }

  class Plain {}

  void l(String @org.jspecify.annotations.Nullable @NonNull ... s) {}
}
";

#[test]
fn a_constructor_receiver_parameter_keeps_the_class_inner() {
    let rows = findings(PARAMETERS, "ClassCanBeStatic");
    assert_eq!(
        rows.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
        vec![9],
        "{rows:?}"
    );
}

#[test]
fn a_qualified_annotation_before_a_spread_is_reported() {
    let rows = findings(PARAMETERS, "UnnecessarilyFullyQualified");
    assert_eq!(
        rows.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
        vec![11],
        "{rows:?}"
    );
    assert!(rows[0].1.contains("org.jspecify.annotations.Nullable"), "{rows:?}");
}
