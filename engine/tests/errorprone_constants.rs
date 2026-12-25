//! Constant folding in the Error Prone engine matches javac for casts, hex floats, conditionals, cross-file constants and final var locals.
use std::path::Path;
use std::process::Command;

type Row = (String, String, u64, String);

fn run_engine(files: &[(&str, &str)], classpath: Option<&Path>, only: &str) -> Vec<Row> {
    let tag = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-consts-{tag}"));
    for (rel, content) in files {
        let path = dir.join(rel);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create dir");
        }
        std::fs::write(&path, content).expect("write source");
    }
    let out = std::env::temp_dir().join(format!("nitpicker-engine-consts-{tag}.json"));
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"));
    cmd.arg(&dir)
        .args(["--rules", "_ErrorProne", "--out"])
        .arg(&out)
        .arg("--errorprone-only")
        .arg(only);
    if let Some(cp) = classpath {
        cmd.arg("--classpath").arg(cp);
    }
    let status = cmd.status().expect("engine runs");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_file(&out);
    let prefix = format!("{}/", dir.display());
    let mut rows: Vec<Row> = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let file = finding["file"].as_str().expect("file");
            (
                file.strip_prefix(&prefix).unwrap_or(file).to_string(),
                finding["rule"].as_str().expect("rule").to_string(),
                finding["line"].as_u64().expect("line"),
                finding["message"]
                    .as_str()
                    .expect("message")
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            )
        })
        .collect();
    rows.sort();
    rows
}

#[test]
fn saturating_casts_char_conditionals_hex_floats_and_null_conditionals() {
    let truth = r#"
package com.google.common.truth;
public class Truth {
    public static DoubleSubject assertThat(double d) { return new DoubleSubject(); }
}
"#;
    let double_subject = r#"
package com.google.common.truth;
public class DoubleSubject {
    public TolerantDoubleComparison isWithin(double tolerance) { return new TolerantDoubleComparison(); }
    public static class TolerantDoubleComparison {
        public void of(double expected) {}
    }
}
"#;
    let probe = r#"
import static com.google.common.truth.Truth.assertThat;
class Probe {
    void test(boolean c) {
        String.format("%c", (int) 3e9);
        String.format("%c", (int) -3e9);
        String.format("%f", false ? 'a' : 1);
        String.format("%c", true ? "a" : "b");
        String.format("%d", true ? "a" : 1);
        String.format("%f", c ? null : null);
        assertThat(1.0).isWithin(1e-9).of(0x1p40);
        assertThat(1.0).isWithin(1e-9).of(true ? 1e12 : 1);
        assertThat(1.0).isWithin(1e-9).of(1e12 > 0 ? 1e12f : 1);
    }
}
"#;
    let rows = run_engine(
        &[
            ("com/google/common/truth/Truth.java", truth),
            ("com/google/common/truth/DoubleSubject.java", double_subject),
            ("Probe.java", probe),
        ],
        None,
        "FormatString,FloatingPointAssertionWithinEpsilon",
    );
    let expected: Vec<Row> = vec![
        ("Probe.java".into(), "FormatString".into(), 5, "[FormatString] invalid Unicode code point: 7fffffff".into()),
        ("Probe.java".into(), "FormatString".into(), 6, "[FormatString] invalid Unicode code point: 80000000".into()),
        ("Probe.java".into(), "FormatString".into(), 7, "[FormatString] illegal format conversion: 'java.lang.Character' cannot be formatted using '%f'".into()),
        ("Probe.java".into(), "FormatString".into(), 8, "[FormatString] illegal format conversion: 'com.google.errorprone.bugpatterns.formatstring.FormatStringValidation$2' cannot be formatted using '%c'".into()),
        ("Probe.java".into(), "FormatString".into(), 9, "[FormatString] illegal format conversion: 'com.google.errorprone.bugpatterns.formatstring.FormatStringValidation$2' cannot be formatted using '%d'".into()),
        ("Probe.java".into(), "FormatString".into(), 10, "[FormatString] illegal format conversion: 'com.google.errorprone.bugpatterns.formatstring.FormatStringValidation$2' cannot be formatted using '%f'".into()),
        ("Probe.java".into(), "FloatingPointAssertionWithinEpsilon".into(), 11, "[FloatingPointAssertionWithinEpsilon] This fuzzy equality check is using a tolerance less than the gap to the next number (which is ~0.00012). You may want a less restrictive tolerance, or to assert equality.".into()),
        ("Probe.java".into(), "FloatingPointAssertionWithinEpsilon".into(), 12, "[FloatingPointAssertionWithinEpsilon] This fuzzy equality check is using a tolerance less than the gap to the next number (which is ~0.00012). You may want a less restrictive tolerance, or to assert equality.".into()),
        ("Probe.java".into(), "FloatingPointAssertionWithinEpsilon".into(), 13, "[FloatingPointAssertionWithinEpsilon] This fuzzy equality check is using a tolerance less than the gap to the next number (which is ~0.00012). You may want a less restrictive tolerance, or to assert equality.".into()),
    ];
    let mut sorted_expected = expected;
    sorted_expected.sort();
    assert_eq!(rows, sorted_expected);
}

#[test]
fn cross_file_primitive_constants_and_final_var_locals() {
    let tag = format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    let lib_src = std::env::temp_dir().join(format!("nitpicker-engine-consts-lib-src-{tag}"));
    let lib_classes = std::env::temp_dir().join(format!("nitpicker-engine-consts-lib-cls-{tag}"));
    std::fs::create_dir_all(&lib_src).expect("create lib src");
    std::fs::create_dir_all(&lib_classes).expect("create lib classes");
    let compiled_src = lib_src.join("Compiled.java");
    std::fs::write(
        &compiled_src,
        "public class Compiled {\n    public static final int CI = 2;\n    public static final char C = 'a';\n}\n",
    )
    .expect("write Compiled.java");
    let javac = std::env::var("JAVA_HOME")
        .map(|home| Path::new(&home).join("bin").join("javac"))
        .unwrap_or_else(|_| Path::new("javac").to_path_buf());
    assert!(
        Command::new(javac)
            .arg("-d")
            .arg(&lib_classes)
            .arg(&compiled_src)
            .env_remove("JAVA_TOOL_OPTIONS")
            .status()
            .expect("javac runs")
            .success()
    );
    let _ = std::fs::remove_dir_all(&lib_src);

    let other = r#"
public class Other {
    public static final int CI = 2;
    public static final char C = 'a';
}
"#;
    let probe = r#"
import java.util.regex.Pattern;
class Probe {
    static final String VIAI = "(" + Other.CI;
    void test() {
        Pattern.compile("(", Other.CI);
        Pattern.compile("" + Other.C + "(");
        Pattern.compile(VIAI);
        final var fv = "(";
        Pattern.compile(fv);
        final var fvi = 2;
        Pattern.compile("(", fvi);
        Pattern.compile("(", Compiled.CI);
        Pattern.compile("" + Compiled.C + "(");
        var nonFinal = "(";
        Pattern.compile(nonFinal);
    }
}
"#;
    let rows = run_engine(
        &[("Other.java", other), ("Probe.java", probe)],
        Some(&lib_classes),
        "InvalidPatternSyntax",
    );
    let _ = std::fs::remove_dir_all(&lib_classes);
    let expected: Vec<Row> = vec![
        (
            "Probe.java".into(),
            "InvalidPatternSyntax".into(),
            6,
            "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 1".into(),
        ),
        (
            "Probe.java".into(),
            "InvalidPatternSyntax".into(),
            7,
            "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 2".into(),
        ),
        (
            "Probe.java".into(),
            "InvalidPatternSyntax".into(),
            8,
            "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 2".into(),
        ),
        (
            "Probe.java".into(),
            "InvalidPatternSyntax".into(),
            10,
            "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 1".into(),
        ),
        (
            "Probe.java".into(),
            "InvalidPatternSyntax".into(),
            12,
            "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 1".into(),
        ),
        (
            "Probe.java".into(),
            "InvalidPatternSyntax".into(),
            13,
            "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 1".into(),
        ),
        (
            "Probe.java".into(),
            "InvalidPatternSyntax".into(),
            14,
            "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 2".into(),
        ),
    ];
    let mut sorted_expected = expected;
    sorted_expected.sort();
    assert_eq!(rows, sorted_expected);
}

#[test]
fn always_throws_string_equality_jdk_float_constants_and_captured_locals() {
    let probe = r#"
import java.time.LocalDate;
import java.util.function.Consumer;
import java.util.regex.Pattern;
class Probe {
    void test() {
        LocalDate.parse("x" + (true ? 1 : 2L));
        LocalDate.parse("x" + (int) Float.NaN);
        LocalDate.parse("x" + (true ? "a" : 1));
        LocalDate.parse("x" + ("a" == "a"));
        LocalDate.parse("x" + ("a" != "b"));
        LocalDate.parse("x" + Character.MIN_RADIX);
        LocalDate.parse("x" + 0x1p3);
        final String a = "(", b = a;
        Pattern.compile(b);
        Runnable r = () -> Pattern.compile(a);
        Runnable anon = new Runnable() {
            public void run() { Pattern.compile(a); }
        };
        class Local {
            void run() { Pattern.compile(a); }
        }
        Consumer<String> shadowed = a -> Pattern.compile(a);
    }
}
"#;
    let rows = run_engine(&[("Probe.java", probe)], None, "AlwaysThrows,InvalidPatternSyntax");
    let expected: Vec<Row> = vec![
        ("Probe.java".into(), "AlwaysThrows".into(), 7, "[AlwaysThrows] This call will fail at runtime with a DateTimeParseException: Text 'x1' could not be parsed at index 0".into()),
        ("Probe.java".into(), "AlwaysThrows".into(), 8, "[AlwaysThrows] This call will fail at runtime with a DateTimeParseException: Text 'x0' could not be parsed at index 0".into()),
        ("Probe.java".into(), "AlwaysThrows".into(), 10, "[AlwaysThrows] This call will fail at runtime with a DateTimeParseException: Text 'xtrue' could not be parsed at index 0".into()),
        ("Probe.java".into(), "AlwaysThrows".into(), 11, "[AlwaysThrows] This call will fail at runtime with a DateTimeParseException: Text 'xtrue' could not be parsed at index 0".into()),
        ("Probe.java".into(), "AlwaysThrows".into(), 12, "[AlwaysThrows] This call will fail at runtime with a DateTimeParseException: Text 'x2' could not be parsed at index 0".into()),
        ("Probe.java".into(), "AlwaysThrows".into(), 13, "[AlwaysThrows] This call will fail at runtime with a DateTimeParseException: Text 'x8.0' could not be parsed at index 0".into()),
        ("Probe.java".into(), "InvalidPatternSyntax".into(), 15, "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 1".into()),
        ("Probe.java".into(), "InvalidPatternSyntax".into(), 16, "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 1".into()),
        ("Probe.java".into(), "InvalidPatternSyntax".into(), 18, "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 1".into()),
        ("Probe.java".into(), "InvalidPatternSyntax".into(), 21, "[InvalidPatternSyntax] Invalid syntax used for a regular expression: Unclosed group near index 1".into()),
    ];
    let mut sorted_expected = expected;
    sorted_expected.sort();
    assert_eq!(rows, sorted_expected);
}
