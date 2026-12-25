//! The sample argument the format checks pick from a type that is a type variable, an intersection bound or a `? super`
//! wildcard: the bound keeps its type arguments, so a `LazyArg<Integer>` is formatted as an Integer.
use std::process::Command;

const FIXTURES: &str = "tests/fixtures/errorprone/com/google/common/flogger";

fn reports(source: &str) -> Vec<(u64, String)> {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-format-bounds-{}", std::process::id()));
    let flogger = dir.join("com/google/common/flogger");
    std::fs::create_dir_all(&flogger).expect("folder");
    for stub in [
        "AbstractLogger.java",
        "FluentLogger.java",
        "LazyArg.java",
        "LoggingApi.java",
    ] {
        std::fs::copy(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(FIXTURES)
                .join(stub),
            flogger.join(stub),
        )
        .expect("stub");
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
    let mut rows: Vec<(u64, String)> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|finding| {
            finding["file"]
                .as_str()
                .is_some_and(|file| file.ends_with("Cases.java"))
                && matches!(finding["rule"].as_str(), Some("FloggerFormatString" | "FormatString"))
        })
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

const SOURCE: &str = "package p;
import com.google.common.flogger.FluentLogger;
import com.google.common.flogger.LazyArg;
import java.util.List;

class Cases {
  private static final FluentLogger logger = FluentLogger.forEnclosingClass();
  interface GenLazy<T> extends LazyArg<T> {}

  <T extends LazyArg<Integer>> void bounded(T t) { logger.atInfo().log(\"%f\", t); }
  <T extends LazyArg<String> & Comparable<T>> void intersection(T t) { logger.atInfo().log(\"%d\", t); }
  void superWildcard(GenLazy<? super Integer> gs) { logger.atInfo().log(\"%d\", gs); }
  void superCall(List<? super Integer> os) { String.format(\"%d\", os.get(0)); }
  void conditional(boolean c) { String.format(\"%f\", c ? null : null); }
  <T extends LazyArg<Integer>> void fine(T t) { logger.atInfo().log(\"%d\", t); }
}
";

#[test]
fn bounds_intersections_and_super_wildcards_keep_their_type_arguments() {
    let rows = reports(SOURCE);
    let lines: Vec<u64> = rows.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, vec![10, 11, 12, 13, 14], "{rows:?}");
    assert!(
        rows[0].1.contains("'java.lang.Integer' cannot be formatted using '%f'"),
        "{}",
        rows[0].1
    );
    assert!(
        rows[1].1.contains("'java.lang.String' cannot be formatted using '%d'"),
        "{}",
        rows[1].1
    );
    for (line, message) in &rows[2..] {
        assert!(
            message.contains("FormatStringValidation$2' cannot be formatted using"),
            "line {line}: {message}"
        );
    }
}
