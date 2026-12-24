//! Checkstyle's IllegalTokenText searches its format anywhere in a literal, so an escaped backslash before `u0009`
//! or `011` (`"\\u0009"`, the six characters of an escape written out) is reported although no special escape
//! says the same. The engine takes a match only when the backslash that starts it is not itself escaped (#5812).
//! This is a known difference from Checkstyle.
use std::process::Command;

const MESSAGE: &str = "Consider using special escape sequence instead of octal value or Unicode escaped value.";

fn is_reported(name: &str, literal: &str) -> bool {
    let name = format!("nitpicker-engine-escaped-backslash-{name}-{}", std::process::id());
    let root = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("e")).expect("dir");
    let source = format!("package e;\n\nclass T {{\n    Object f = {literal};\n}}\n");
    std::fs::write(root.join("e/T.java"), source).expect("write");
    let out = root.join("out.json");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .arg(&root)
        .args(["--rules", "Checkstyle", "--out"])
        .arg(&out)
        .status()
        .expect("engine runs");
    let text = std::fs::read_to_string(&out);
    let _ = std::fs::remove_dir_all(&root);
    assert!(status.success());
    let report: serde_json::Value = serde_json::from_str(&text.expect("report")).expect("json");
    let findings = report["findings"].as_array().expect("findings");
    findings.iter().any(|finding| finding["message"] == MESSAGE)
}

#[test]
fn an_escape_after_an_even_number_of_backslashes_is_reported() {
    for (name, literal) in [
        ("unicode", r#""\u0009""#),
        ("unicode-after-pair", r#""\\\u0009""#),
        ("octal", r#""\011""#),
        ("octal-after-pair", r#""\\\011""#),
        ("character", r"'\011'"),
        ("later-in-the-literal", r#""\\u0009 and \011""#),
        ("text-block", "\"\"\"\n        \\011\n        \"\"\""),
    ] {
        assert!(is_reported(name, literal), "{literal} is an escape");
    }
}

#[test]
fn an_escaped_backslash_before_the_digits_is_not_an_escape() {
    for (name, literal) in [
        ("pair-unicode", r#""\\u0009""#),
        ("pair-octal", r#""\\011""#),
        ("two-pairs", r#""\\\\u0009""#),
        ("pair-in-text", r#""a tab is \\u0009 in JSON""#),
        ("pair-text-block", "\"\"\"\n        \\\\u0009\n        \"\"\""),
    ] {
        assert!(!is_reported(name, literal), "{literal} holds no escape");
    }
}
