use std::path::PathBuf;
use std::process::Command;

const MANIFEST: &str = r#"{"dependencies": {"lodash": "^4.17.21"}}"#;
const USER: &str = "import { merge } from 'lodash';\nexport const both = merge;\n";
const ESCAPE: &str = "text.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&')";
const LOOP: &str = "const out: T[][] = [];\n  for (let i = 0; i < items.length; i += size) {\n    out.push(items.slice(i, i + size));\n  }\n  return out;";
const COMMONS: &str =
    "import org.apache.commons.lang3.StringUtils;\nclass Used { boolean a = StringUtils.isBlank(\"\"); }\n";

fn messages(name: &str, files: &[(&str, &str)]) -> Vec<String> {
    let root: PathBuf = std::env::temp_dir().join(format!("np-copies-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().expect("folder")).expect("folder");
        std::fs::write(path, text).expect("fixture");
    }
    let names: Vec<&str> = files.iter().map(|(file, _)| *file).filter(|file| !file.ends_with(".json")).collect();
    std::fs::write(root.join("list.txt"), names.join("\n")).expect("list");
    let status = Command::new(env!("CARGO_BIN_EXE_nitpicker-engine"))
        .args(["stated-values", "--rules", "library-copy", "--project"])
        .arg(&root)
        .arg("--files")
        .arg(root.join("list.txt"))
        .arg("--out")
        .arg(root.join("out.json"))
        .status()
        .expect("engine");
    assert!(status.success());
    let text = std::fs::read_to_string(root.join("out.json")).expect("report");
    let report: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(report["handBacks"], serde_json::json!([]), "{name}");
    let _ = std::fs::remove_dir_all(&root);
    let found = report["findings"].as_array().expect("findings").iter();
    found
        .map(|it| {
            format!(
                "{}:{} {}",
                it["file"].as_str().expect("file"),
                it["line"],
                it["message"].as_str().expect("message")
            )
        })
        .collect()
}

fn script(name: &str, source: &str) -> usize {
    messages(name, &[("package.json", MANIFEST), ("src/user.ts", USER), ("src/a.ts", source)]).len()
}

fn java(name: &str, member: &str) -> usize {
    let source = format!("class A {{\n    {member}\n}}\n");
    messages(
        name,
        &[("pom.xml", "<project/>"), ("src/main/java/Used.java", COMMONS), ("src/main/java/A.java", &source)],
    )
    .len()
}

#[test]
fn the_message_names_the_library_function_and_who_uses_the_library() {
    let source = format!("export function quote(text: string): string {{\n  return {ESCAPE};\n}}\n");
    let files = [("package.json", MANIFEST), ("src/user.ts", USER), ("src/a.ts", source.as_str())];
    let told = "src/a.ts:1 `quote` escapes text for a regular expression, as `escapeRegExp` of `lodash` does, and 1 file of this package imports that library. Call it instead.";
    assert_eq!(messages("told", &files), [told]);
}

#[test]
fn other_spellings_of_the_same_body_are_found() {
    let html = "text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/\"/g, '&quot;').replace(/'/g, \"&#39;\")";
    let sources = [
        "const f = (s: string) => s.replace(/[\\\\^$.*+?()[\\]{}|]/g, '\\\\$&');".to_string(),
        "const f = (s: string): string => { return s.replaceAll(/[.*+?^${}()|[\\]\\\\]/g, String.raw`\\$&`); };"
            .to_string(),
        "class A { private quote(s: string) { return s.replace(/([.*+?^${}()|[\\]\\\\])/g, '\\\\$1'); } }".to_string(),
        format!("function f(text: string) {{ return {html}; }}"),
    ];
    for (at, source) in sources.iter().enumerate() {
        assert_eq!(script(&format!("spelled-{at}"), source), 1, "{source}");
    }
}

#[test]
fn a_body_that_can_answer_otherwise_is_left_alone() {
    let sources = [
        "const f = (s: string) => s.replace(/[.*+?^${}()|[\\]\\\\-]/g, '\\\\$&');".to_string(),
        "const f = (s: string) => s.replace(/[.*+?^${}()|[\\]]/g, '\\\\$&');".to_string(),
        "const f = (s: string) => s.replace(/[.*+?^${}()|[\\]\\\\]/, '\\\\$&');".to_string(),
        "const f = (s: string) => s?.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&');".to_string(),
        "const f = (s: string) => s.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&').trim();".to_string(),
        format!("const f = (text: string | undefined) => {ESCAPE};"),
        format!("const f = (text?: string) => {ESCAPE};"),
        format!("const f = (text: string = 'a') => {ESCAPE};"),
        format!("const f = (text) => {ESCAPE};"),
        format!("const f = async (text: string) => {ESCAPE};"),
        format!("class A {{ quote(text: string) {{ return {ESCAPE}; }} }}"),
        format!("let text = ''; const f = (other: string) => {ESCAPE};"),
    ];
    for (at, source) in sources.iter().enumerate() {
        assert_eq!(script(&format!("differs-{at}"), source), 0, "{source}");
    }
}

fn chunks(before: &str, call: &str) -> String {
    format!(
        "{before}function split<T>(items: T[], size: number): T[][] {{\n  {LOOP}\n}}\nexport const all = (list: string[]) => {call};\n"
    )
}

#[test]
fn chunks_are_found_when_every_size_is_a_whole_number() {
    let sources = [
        chunks("", "split(list, 100)"),
        chunks("const SIZE = 50;\n", "split(list, SIZE)"),
        format!(
            "class A {{\n  private static readonly SIZE = 10;\n  private split<T>(items: T[], size: number) {{\n  {LOOP}\n  }}\n  all(list: string[]) {{ return this.split(list, A.SIZE); }}\n}}\n"
        ),
    ];
    for (at, source) in sources.iter().enumerate() {
        assert_eq!(script(&format!("chunks-{at}"), source), 1, "{source}");
    }
}

#[test]
fn chunks_of_an_unknown_size_are_left_alone() {
    let sources = [
        chunks("", "split(list, list.length / 3)"),
        chunks("", "split(list, 0)"),
        chunks("", "split(list, 2.5)"),
        chunks("let SIZE = 50;\n", "split(list, SIZE)"),
        chunks("const SIZE = Number(process.env.SIZE);\n", "split(list, SIZE)"),
        chunks("", "[split(list, 5), split(list, list.length)]"),
        chunks("", "[split(list, 5), [list].map(split)]"),
        chunks("", "list"),
        chunks("export ", "split(list, 5)"),
        format!("{}export {{ split }};\n", chunks("", "split(list, 5)")),
        format!(
            "class A {{\n  static SIZE = 10;\n  private split<T>(items: T[], size: number) {{\n  {LOOP}\n  }}\n  all(list: string[]) {{ return this.split(list, A.SIZE); }}\n}}\n"
        ),
        format!(
            "function split(items: string, size: number) {{\n  {}\n}}\nsplit('abc', 2);\n",
            LOOP.replace("T[][]", "string[]")
        ),
    ];
    for (at, source) in sources.iter().enumerate() {
        assert_eq!(script(&format!("sizes-{at}"), source), 0, "{source}");
    }
}

#[test]
fn a_library_the_package_does_not_use_is_never_suggested() {
    let source = format!("export const quote = (text: string) => {ESCAPE};\n");
    let source = source.as_str();
    let types = "import type { Dictionary } from 'lodash';\nexport type A = Dictionary<string>;\n";
    let dev = r#"{"devDependencies": {"lodash": "^4.17.21"}}"#;
    let old = r#"{"dependencies": {"lodash": "^3.10.0"}}"#;
    let one = r#"{"dependencies": {"lodash.merge": "^4.6.2"}}"#;
    let merge = "import merge from 'lodash.merge';\nexport const both = merge;\n";
    let cases: [&[(&str, &str)]; 7] = [
        &[("package.json", MANIFEST), ("src/a.ts", source)],
        &[("package.json", MANIFEST), ("src/user.ts", types), ("src/a.ts", source)],
        &[("package.json", MANIFEST), ("src/user.test.ts", USER), ("src/a.ts", source)],
        &[("package.json", dev), ("src/user.ts", USER), ("src/a.ts", source)],
        &[("package.json", old), ("src/user.ts", USER), ("src/a.ts", source)],
        &[("package.json", one), ("src/user.ts", merge), ("src/a.ts", source)],
        &[("package.json", MANIFEST), ("src/user.ts", USER), ("b/package.json", "{}"), ("b/a.ts", source)],
    ];
    for (at, files) in cases.iter().enumerate() {
        assert_eq!(messages(&format!("unused-{at}"), files), Vec::<String>::new(), "case {at}");
    }
}

#[test]
fn a_package_with_only_that_function_is_enough() {
    let manifest = r#"{"dependencies": {"lodash.escaperegexp": "^4.1.2"}}"#;
    let user = "import escape from 'lodash.escaperegexp';\nexport const one = escape;\n";
    let source = format!("export const quote = (text: string) => {ESCAPE};\n");
    let found = messages("single", &[("package.json", manifest), ("src/user.ts", user), ("src/a.ts", &source)]);
    assert!(found[0].contains("as the function of `lodash.escaperegexp` does"), "{found:?}");
}

#[test]
fn a_version_kept_in_a_workspace_catalog_counts_as_recent() {
    let manifest = r#"{"dependencies": {"lodash": "catalog:"}}"#;
    let source = format!("export const quote = (text: string) => {ESCAPE};\n");
    let found = messages("catalog", &[("package.json", manifest), ("src/user.ts", USER), ("src/a.ts", &source)]);
    assert_eq!(found.len(), 1);
}

#[test]
fn private_java_text_tests_are_found() {
    let members = [
        "private static boolean isBlank(String value) { return value == null || value.isBlank(); }",
        "private boolean blank(@Nullable final String value) { return value == null || value.isBlank(); }",
        "private static boolean hasText(String value) { return value != null && !value.isBlank(); }",
        "private static boolean isEmpty(String value) { return null == value || value.length() == 0; }",
        "private static boolean isNotEmpty(String value) { return value != null && !value.isEmpty(); }",
    ];
    for (at, member) in members.iter().enumerate() {
        assert_eq!(java(&format!("java-{at}"), member), 1, "{member}");
    }
}

#[test]
fn java_methods_that_mean_something_else_are_left_alone() {
    let members = [
        "public static boolean isBlank(String value) { return value == null || value.isBlank(); }",
        "private static boolean isBlank(String value) { return value == null || value.trim().isEmpty(); }",
        "private static boolean isBlank(String value) { return value == null && value.isBlank(); }",
        "private static boolean isBlank(String value) { return other == null || value.isBlank(); }",
        "private static boolean isEmpty(List<String> value) { return value == null || value.isEmpty(); }",
        "private static boolean isGroupUnset(String value) { return value == null || value.isBlank(); }",
        "private boolean isBlank() { return value == null || value.isBlank(); }",
        "private static boolean isBlank(String... value) { return value == null || value.isBlank(); }",
    ];
    for (at, member) in members.iter().enumerate() {
        assert_eq!(java(&format!("java-quiet-{at}"), member), 0, "{member}");
    }
}

#[test]
fn spring_answers_only_what_it_has() {
    let spring =
        "import org.springframework.util.StringUtils;\nclass Used { boolean a = StringUtils.hasText(\"\"); }\n";
    let body = "class A {\n    private boolean isBlank(String a) { return a == null || a.isBlank(); }\n    private boolean hasText(String a) { return a != null && !a.isBlank(); }\n}\n";
    let found = messages("spring", &[("pom.xml", "<project/>"), ("Used.java", spring), ("A.java", body)]);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("A.java:3 `hasText` tests for text that is not blank, as `StringUtils.hasText` of"),
        "{found:?}"
    );
}
