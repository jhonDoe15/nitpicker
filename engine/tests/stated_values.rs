use std::path::PathBuf;
use std::process::Command;

fn project(name: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!("np-stated-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    root
}

fn reported(name: &str, files: &[(&str, &str)]) -> Vec<(String, String, u64)> {
    let root = project(name, files);
    let list = root.join("list.txt");
    let out = root.join("out.json");
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).collect();
    std::fs::write(&list, names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["stated-values", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(&list)
        .arg("--out")
        .arg(&out)
        .status()
        .expect("engine");
    assert!(status.success());
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&out).expect("report")).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]));
    let found = report["findings"]
        .as_array()
        .expect("findings")
        .iter()
        .map(|finding| {
            let text = |key: &str| finding[key].as_str().expect("text").to_string();
            (text("rule"), text("file"), finding["line"].as_u64().expect("line"))
        })
        .collect();
    let _ = std::fs::remove_dir_all(&root);
    found
}

fn at(rule: &str, file: &str, line: u64) -> (String, String, u64) {
    (rule.to_string(), file.to_string(), line)
}

#[test]
fn a_format_written_in_two_typescript_modules_is_reported_in_both() {
    let found = reported(
        "formats",
        &[
            (
                "src/a.ts",
                "const SOURCE = /\\.[cm]?[jt]sx?$/u;\nexport const a = (p: string) => SOURCE.test(p);\n",
            ),
            (
                "src/b.ts",
                "export const b = (p: string) => new RegExp('\\\\.[cm]?[jt]sx?$', 'u').test(p);\n",
            ),
        ],
    );
    assert_eq!(
        found,
        [
            at("repeated-format", "src/a.ts", 1),
            at("repeated-format", "src/b.ts", 1)
        ]
    );
}

#[test]
fn java_and_rust_formats_are_reported_outside_tests() {
    let found = reported(
        "jvm",
        &[
            (
                "src/main/java/a/A.java",
                "class A { static final Object P = Pattern.compile(\"[a-z]+-\\\\d{4}-id\"); }\n",
            ),
            (
                "src/main/java/a/B.java",
                "class B { Object p() { return Pattern.compile(\"[a-z]+-\\\\d{4}-id\"); } }\n",
            ),
            (
                "src/lib.rs",
                "fn a() { regex::Regex::new(r\"^rel-v(\\d+)\\.(\\d+)$\"); }\n",
            ),
            ("src/b.rs", "fn b() { Regex::new(r\"^rel-v(\\d+)\\.(\\d+)$\"); }\n"),
            (
                "src/c.rs",
                "#[cfg(test)]\nmod tests { fn c() { Regex::new(r\"^tag-x(\\d+)\\.(\\d+)$\"); } }\n",
            ),
            ("src/d.rs", "fn d() { Regex::new(r\"^tag-x(\\d+)\\.(\\d+)$\"); }\n"),
        ],
    );
    let files: Vec<&str> = found.iter().map(|(_, file, _)| file.as_str()).collect();
    assert_eq!(
        files,
        [
            "src/b.rs",
            "src/lib.rs",
            "src/main/java/a/A.java",
            "src/main/java/a/B.java"
        ]
    );
}

#[test]
fn short_plain_and_separate_formats_are_not_reported() {
    let split = "export const a = (t: string) => t.split(/\\r\\n?|\\n/u);\nexport const b = /\\boverride\\b/u;\n";
    let own = "export const c = /^[0-9a-f]{64}$/u;\n";
    let found = reported(
        "quiet",
        &[
            ("src/a.ts", split),
            ("src/b.ts", split),
            ("one/package.json", "{}"),
            ("one/a.ts", own),
            ("two/package.json", "{}"),
            ("two/a.ts", own),
            ("src/c.test.ts", own),
            ("src/d.ts", own),
        ],
    );
    assert_eq!(found, []);
}

#[test]
fn a_union_that_restates_a_list_the_modules_share_is_reported() {
    let found = reported(
        "union",
        &[
            ("src/types.ts", "export type When = 'always' | 'never' | 'failed';\n"),
            (
                "src/check.ts",
                concat!(
                    "import type { When } from './types.ts';\n",
                    "export function check(value: When) {\n",
                    "  const allowed = ['always', 'never', 'failed'];\n",
                    "  return allowed.includes(value);\n",
                    "}\n",
                ),
            ),
        ],
    );
    assert_eq!(found, [at("restated-list", "src/types.ts", 1)]);
}

#[test]
fn unrelated_derived_and_subset_unions_are_not_reported() {
    let found = reported(
        "unrelated",
        &[
            ("src/a.ts", "export type Level = 'low' | 'medium' | 'high';\n"),
            ("src/b.ts", "export const PRIORITIES = ['low', 'medium', 'high'];\n"),
            (
                "src/c.ts",
                concat!(
                    "const ROLES = ['a', 'b', 'c'] as const;\n",
                    "export type Role = (typeof ROLES)[number];\n",
                    "export type Some = 'a' | 'b' | 'd';\n",
                    "export type Same = 'x' | 'y' | 'z';\n",
                    "export type Other = 'x' | 'y' | 'z';\n",
                ),
            ),
        ],
    );
    assert_eq!(found, []);
}

#[test]
fn a_java_list_of_an_enum_is_reported() {
    let found = reported(
        "enum",
        &[
            (
                "src/main/java/a/Role.java",
                "package a;\nenum Role { ADMIN, EDITOR, VIEWER }\n",
            ),
            (
                "src/main/java/a/Roles.java",
                concat!(
                    "package a;\n",
                    "class Roles {\n",
                    "  static final List<String> ALL = List.of(\"ADMIN\", \"EDITOR\", \"VIEWER\");\n",
                    "}\n",
                ),
            ),
        ],
    );
    assert_eq!(found, [at("restated-list", "src/main/java/a/Roles.java", 3)]);
}

#[test]
fn java_escapes_are_not_characters_of_the_format() {
    let spaced = "class A { Object p = Pattern.compile(\"^\\\\s*\\\\d+\\\\s*$\"); }\n";
    let found = reported("escapes", &[("src/A.java", spaced), ("src/B.java", spaced)]);
    assert_eq!(found, []);
}

#[test]
fn rust_tests_behind_comments_and_combined_conditions_are_not_read() {
    let used = "fn a() { Regex::new(r\"^rel-v(\\d+)\\.(\\d+)$\"); }\n";
    let commented = format!("#[cfg(test)]\n// why\nmod t {{ {used} }}\n");
    let combined = format!("#[cfg(all(test, unix))]\nmod t {{ {used} }}\n");
    let whole = format!("#![cfg(test)]\n{used}");
    let found = reported(
        "tests",
        &[
            ("src/a.rs", used),
            ("src/b.rs", &commented),
            ("src/c.rs", &combined),
            ("src/d.rs", &whole),
        ],
    );
    assert_eq!(found, []);
}

#[test]
fn a_new_java_array_of_an_enum_is_reported_and_a_reassigned_list_is_no_source() {
    let found = reported(
        "arrays",
        &[
            ("src/Role.java", "enum Role { ADMIN, EDITOR, VIEWER }\n"),
            (
                "src/Roles.java",
                "class Roles { Object ALL = new String[] {\"ADMIN\", \"EDITOR\", \"VIEWER\"}; }\n",
            ),
            (
                "src/size.ts",
                concat!(
                    "export type Size = 'small' | 'medium' | 'large';\n",
                    "export function f() {\n",
                    "  let tmp = ['large', 'medium', 'small'];\n",
                    "  return tmp;\n",
                    "}\n",
                ),
            ),
        ],
    );
    assert_eq!(found, [at("restated-list", "src/Roles.java", 1)]);
}

const CODE: &str = "\"[A-Z]{2}-\\\\d{4}-[a-z]+\"";

fn java_formats(name: &str, members: &[&str]) -> Vec<String> {
    let files: Vec<(String, String)> = members
        .iter()
        .enumerate()
        .map(|(at, member)| {
            (
                format!("src/main/java/a/A{at}.java"),
                format!("class A{at} {{\n  {member}\n}}\n"),
            )
        })
        .collect();
    let given: Vec<(&str, &str)> = files
        .iter()
        .map(|(file, text)| (file.as_str(), text.as_str()))
        .collect();
    let named = |(_, file, line): (String, String, u64)| format!("{}:{line}", file.rsplit('/').next().expect("name"));
    reported(name, &given).into_iter().map(named).collect()
}

#[test]
fn java_formats_given_to_string_methods_and_annotations_are_read() {
    let found = java_formats(
        "string-methods",
        &[
            &format!("static final Pattern CODE = Pattern.compile({CODE});"),
            &format!("boolean valid(String code) {{ return code.matches({CODE}); }}"),
            &format!("String clean(String code) {{ return code.trim().replaceAll({CODE}, \"\"); }}"),
            &format!("String first(Item item) {{ return item.code().replaceFirst({CODE}, \"?\"); }}"),
            &format!("String[] parts(String line) {{ return line.split({CODE}, 2); }}"),
            &format!("boolean known(String code) {{ return Pattern.matches({CODE}, code); }}"),
            &format!("@Pattern(regexp = {CODE}, message = \"wrong code\") String code;"),
        ],
    );
    assert_eq!(
        found,
        [
            "A0.java:2",
            "A1.java:2",
            "A2.java:2",
            "A3.java:2",
            "A4.java:2",
            "A5.java:2",
            "A6.java:2"
        ]
    );
}

#[test]
fn java_texts_that_are_no_format_are_not_read() {
    let quiet = [
        format!("String plain(String code) {{ return code.replace({CODE}, \"\"); }}"),
        format!("boolean same(String code) {{ return code.equals({CODE}); }}"),
        format!("boolean rule(Rules rules, String code) {{ return rules.matches({CODE}, code, 3); }}"),
        "String[] words(String line) { return line.split(\"\\\\s*,\\\\s*\"); }".to_string(),
        format!("@Size(message = {CODE}) String code;"),
    ];
    for (at, member) in quiet.iter().enumerate() {
        assert_eq!(
            java_formats(&format!("no-format-{at}"), &[member, member]),
            [""; 0],
            "{member}"
        );
    }
}

#[test]
fn a_java_format_with_flags_is_another_format_than_one_without() {
    let found = java_formats(
        "flags",
        &[
            &format!("Pattern any = Pattern.compile({CODE}, Pattern.CASE_INSENSITIVE);"),
            &format!("boolean valid(String code) {{ return code.matches({CODE}); }}"),
        ],
    );
    assert_eq!(found, [""; 0]);
}
