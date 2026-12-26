//! Where the engine's ESTree view follows typescript-estree rather than the specification: the cooked text of
//! tagged templates and of template literal types, the character references of JSX attribute strings, lone
//! surrogate halves, and `using` at the top of a script. Each case is a whole file that the ESLint rule answers as
//! the expectation says.
mod lint_rows;
use std::process::Command;

const RULES: &str = "no-hardcoded-secret,no-unescaped-filter-value,react-field-has-label";
const KEY: &str = "ghp_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// (file name, source, whether a rule reports it)
fn cases() -> Vec<(&'static str, String, bool)> {
    vec![
        ("open_brace.ts", format!("tag`{KEY}\\u{{`;"), true),
        ("octal.ts", format!("tag`{KEY}\\1`;"), true),
        ("leading_zero_octal.ts", format!("tag`{KEY}\\01`;"), true),
        ("big_code_point.ts", format!("tag`{KEY}\\u{{110000}}`;"), true),
        ("escaped_backslash_before_x.ts", format!("tag`{KEY}\\\\x`;"), false),
        ("untagged_valid.ts", format!("const a = `{KEY}\\u0041`;"), true),
        (
            "filter_after_odd_escape.ts",
            "export const a = (n: string) => sql`a\\u{zz} like ${n}`;".to_string(),
            true,
        ),
        (
            "hex_reference.tsx",
            "const a = <A x=\"&#x41;KIAIOSFODNN7EXAMPLE\"/>;".to_string(),
            true,
        ),
        (
            "named_reference.tsx",
            "const a = <A x=\"Bearer &quot;Abc123\"/>;".to_string(),
            false,
        ),
        (
            "unknown_reference.tsx",
            "const a = <A x=\"AKIAIOSFODNN7EXAMPLE&nosuch;\"/>;".to_string(),
            true,
        ),
        (
            "using_in_script.ts",
            "using password = \"Abc123xyz9\";".to_string(),
            true,
        ),
        (
            "template_type_odd_escape.ts",
            format!("type A = `\\unicode {KEY}`;"),
            true,
        ),
        (
            "template_type_scanned_text.ts",
            "type A = `ghp_aaaaaaaaaaaaaa\\x61\\u{zz}aaaaaaaaaaaaaaaaaaaa`;".to_string(),
            false,
        ),
        ("lone_half_reference.tsx", label("&#xD800;", "{\"\\uD800\"}"), false),
        (
            "pair_of_half_references.tsx",
            label("&#xD83D;&#xDE00;", "\"\u{1F600}\""),
            false,
        ),
        (
            "decimal_pair_of_half_references.tsx",
            label("&#55357;&#56832;", "\"\u{1F600}\""),
            false,
        ),
        ("reference_without_semicolon.tsx", label("a&amp", "\"a&\""), true),
        ("reference_outside_the_table.tsx", label("&lang;", "\"\u{3008}\""), true),
    ]
}

/// A labelled field whose label points at `target` and whose input has the id `id`, written as JSX.
fn label(target: &str, id: &str) -> String {
    format!("export const A = () => <div><label htmlFor=\"{target}\">x</label><input id={id} /></div>;")
}

fn run(cases: &[(&str, String)], rules: &str) -> Vec<u8> {
    let dir = std::env::temp_dir().join(format!(
        "nitpicker-engine-estree-view-{}-{}",
        std::process::id(),
        cases.len()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut lines = Vec::new();
    for (name, source) in cases {
        std::fs::write(dir.join(name), source).expect("file");
        lines.push(format!("{}\t{name}", dir.join(name).display()));
    }
    let list = dir.join("list.tsv");
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["typescript-lint", "--rules", rules, "--files"])
        .arg(&list)
        .output()
        .expect("engine runs");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(output.status.success());
    output.stdout
}

#[test]
fn view_follows_typescript_estree() {
    let files: Vec<(&str, String)> = cases().into_iter().map(|(name, source, _)| (name, source)).collect();
    let rows: Vec<Vec<serde_json::Value>> = lint_rows::rows(run(&files, RULES));
    let reported: Vec<&str> = rows.iter().filter_map(|row| row[0].as_str()).collect();
    for (name, _, expected) in cases() {
        assert_eq!(reported.contains(&name), expected, "{name}: {rows:?}");
    }
    assert!(rows.iter().all(|row| row[1] != "!parse"), "{rows:?}");
}

/// A message that quotes a string holding a lone surrogate half writes the half as `JSON.stringify` does.
#[test]
fn messages_write_lone_halves_as_escapes() {
    let files = [
        (
            "member.ts",
            "a[\"\\uD800password\"] = \"Abc123xyz9\";\nexport {};\n".to_string(),
        ),
        ("plain.ts", "const password = \"Abc123xyz9\";\nexport {};\n".to_string()),
    ];
    let written = String::from_utf8(run(&files, "no-hardcoded-secret")).expect("utf-8");
    assert!(written.contains("Read `\\ud800password` from"), "{written}");
    assert!(written.contains("Read `password` from"), "{written}");
    assert!(
        !written.contains('\u{fffd}') && !written.chars().any(|character| u32::from(character) >= 0x10_0000),
        "{written}"
    );
}
