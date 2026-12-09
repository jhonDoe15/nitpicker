//! Where the engine's ESTree view follows typescript-estree rather than the specification: the cooked text of
//! tagged templates, the character references of JSX attribute strings, and `using` at the top of a script.
//! Each case is a whole file that the ESLint rule answers as the expectation says.
use std::process::Command;

const RULES: &str = "no-hardcoded-secret,no-unescaped-filter-value";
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
        ("filter_after_odd_escape.ts", "export const a = (n: string) => sql`a\\u{zz} like ${n}`;".to_string(), true),
        ("hex_reference.tsx", "const a = <A x=\"&#x41;KIAIOSFODNN7EXAMPLE\"/>;".to_string(), true),
        ("named_reference.tsx", "const a = <A x=\"Bearer &quot;Abc123\"/>;".to_string(), false),
        ("unknown_reference.tsx", "const a = <A x=\"AKIAIOSFODNN7EXAMPLE&nosuch;\"/>;".to_string(), true),
        ("using_in_script.ts", "using password = \"Abc123xyz9\";".to_string(), true),
    ]
}

#[test]
fn view_follows_typescript_estree() {
    let dir = std::env::temp_dir().join(format!("nitpicker-engine-estree-view-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut lines = Vec::new();
    for (name, source, _) in cases() {
        std::fs::write(dir.join(name), source).expect("file");
        lines.push(format!("{}\t{name}", dir.join(name).display()));
    }
    let list = dir.join("list.tsv");
    std::fs::write(&list, lines.join("\n")).expect("list");
    let output = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine")).args(["typescript-lint", "--format", "legacy", "--rules", RULES, "--files"]).arg(&list).output().expect("engine runs");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(output.status.success());
    let rows: Vec<Vec<serde_json::Value>> = serde_json::from_slice(&output.stdout).expect("json");
    let reported: Vec<&str> = rows.iter().filter_map(|row| row[0].as_str()).collect();
    for (name, _, expected) in cases() {
        assert_eq!(reported.contains(&name), expected, "{name}: {rows:?}");
    }
    assert!(rows.iter().all(|row| row[1] != "!parse"), "{rows:?}");
}
