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
    let names: Vec<&str> = files
        .iter()
        .map(|(file, _)| *file)
        .filter(|file| file.ends_with(".ts") || file.ends_with(".java"))
        .collect();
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
    messages(
        name,
        &[("package.json", MANIFEST), ("src/user.ts", USER), ("src/a.ts", source)],
    )
    .len()
}

fn java(name: &str, member: &str) -> usize {
    let source = format!("class A {{\n    {member}\n}}\n");
    messages(
        name,
        &[
            ("pom.xml", "<project/>"),
            ("src/main/java/Used.java", COMMONS),
            ("src/main/java/A.java", &source),
        ],
    )
    .len()
}

#[test]
fn the_message_names_the_library_function_and_who_uses_the_library() {
    let source = format!("export function quote(text: string): string {{\n  return {ESCAPE};\n}}\n");
    let files = [
        ("package.json", MANIFEST),
        ("src/user.ts", USER),
        ("src/a.ts", source.as_str()),
    ];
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

fn split_method(members: &str, result: &str) -> String {
    let body = if result.starts_with('{') {
        result.to_string()
    } else {
        format!("{{ return {result}; }}")
    };
    format!(
        "export class A {{\n  {members}\n  private split<T>(items: T[], size: number) {{\n  {LOOP}\n  }}\n  all(list: string[], other: {{ size: number }}) {body}\n}}\nexport class D {{ readonly size = 10; static readonly SIZE = 10; }}\n"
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
    let sources = sources.iter().cloned().chain([
        split_method("private readonly size = 10;", "this.split(list, this.size)"),
        chunks("", "split(list, 5)").replace("items: T[]", "items: ReadonlyArray<T>"),
        format!(
            "export const all = (list: string[]) => {{\n  {}  return split(list, 5);\n}};\n",
            chunks("", "0")
                .lines()
                .take(7)
                .map(|line| format!("{line}\n"))
                .collect::<String>()
        ),
    ]);
    for (at, source) in sources.enumerate() {
        assert_eq!(script(&format!("chunks-{at}"), &source), 1, "{source}");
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
fn a_field_of_another_object_or_a_changeable_one_is_no_known_size() {
    let sources = [
        split_method("", "this.split(list, other.size)"),
        split_method(
            "constructor(private readonly size: number) {}",
            "this.split(list, this.size)",
        ),
        split_method(
            "private readonly size: number = 10; constructor(size: number) { this.size = size; }",
            "this.split(list, this.size)",
        ),
        split_method("protected readonly size = 10;", "this.split(list, this.size)"),
        split_method("private size = 10;", "this.split(list, this.size)"),
        split_method("", "[this.split(list, 2), this['split'](list, other.size)]"),
        split_method(
            "",
            "{ const { split } = this; return [this.split(list, 2), split(list, 0)]; }",
        ),
        split_method("", "this.split(...[list, 2])"),
        chunks("", "split(list, 5)").replace("export const", "const"),
        chunks("", "split(list, 5)").replace("items: T[]", "items: Array<T> | Uint8Array<ArrayBuffer>"),
        chunks("", "split(list, 5)").replace("size: number", "size: 5 | 0"),
    ];
    for (at, source) in sources.iter().enumerate() {
        assert_eq!(script(&format!("fields-{at}"), source), 0, "{source}");
    }
}

#[test]
fn a_pattern_or_replacement_with_another_meaning_is_left_alone() {
    let sources = [
        "const f = (s: string) => s.replace(/[.*+?^${}()|[\\]\\\\]/g, String.raw`$&`);",
        "const f = (s: string) => s.replace(/[.*+?^${}()|[]\\\\]/g, '\\\\$&');",
        "const f = (s: string) => s.replace(/[]$()|{}.[*+?^\\\\]/g, '\\\\$&');",
        "function f(this: string, s: string) { return s.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&'); }",
        "function* f(s: string) { return s.replace(/[.*+?^${}()|[\\]\\\\]/g, '\\\\$&'); }",
    ];
    for (at, source) in sources.iter().enumerate() {
        assert_eq!(script(&format!("meaning-{at}"), source), 0, "{source}");
    }
}

fn versioned(name: &str, manifest: &str) -> usize {
    let source = format!("export const quote = (text: string) => {ESCAPE};\n");
    messages(
        name,
        &[("package.json", manifest), ("src/user.ts", USER), ("src/a.ts", &source)],
    )
    .len()
}

#[test]
fn the_lowest_version_a_range_allows_decides() {
    let recent = ["^4", "4", "~4.0", ">=4", "4.x", "4.*", "^4.0.0 || ^5.0.0", ">=4.1 <5"];
    let unknown = [
        "^3 || ^4",
        ">=3 <5",
        "3.x",
        "*",
        "latest",
        "npm:other@4.0.0",
        "git+https://example.com/a.git",
    ];
    for (wanted, ranges) in [(1, recent.as_slice()), (0, unknown.as_slice())] {
        for (at, range) in ranges.iter().enumerate() {
            let manifest = format!(r#"{{"dependencies": {{"lodash": "{range}"}}}}"#);
            assert_eq!(versioned(&format!("range-{wanted}-{at}"), &manifest), wanted, "{range}");
        }
    }
}

#[test]
fn an_older_escape_that_also_replaces_backticks_is_not_suggested() {
    let source = "export const html = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/\"/g, '&quot;').replace(/'/g, '&#39;');\n";
    for (range, wanted) in [("^4.17.0", 1), ("^4.15.0", 0)] {
        let manifest = format!(r#"{{"dependencies": {{"lodash": "{range}"}}}}"#);
        let files = [
            ("package.json", manifest.as_str()),
            ("src/user.ts", USER),
            ("src/a.ts", source),
        ];
        assert_eq!(messages(&format!("backtick-{wanted}"), &files).len(), wanted, "{range}");
    }
}

#[test]
fn an_optional_peer_is_not_there_for_everyone() {
    let peer = r#"{"peerDependencies": {"lodash": "^4.0.0"}}"#;
    let optional =
        r#"{"peerDependencies": {"lodash": "^4.0.0"}, "peerDependenciesMeta": {"lodash": {"optional": true}}}"#;
    assert_eq!(versioned("peer", peer), 1);
    assert_eq!(versioned("peer-optional", optional), 0);
}

#[test]
fn the_library_the_file_imports_is_named_before_the_most_used_one() {
    let manifest = r#"{"dependencies": {"lodash": "^4.17.21", "es-toolkit": "^1.30.0"}}"#;
    let own =
        format!("import {{ omit }} from 'es-toolkit/object';\nexport const quote = (text: string) => {ESCAPE};\n");
    let other = format!("export const quote = (text: string) => {ESCAPE};\n");
    let files = [
        ("package.json", manifest),
        ("src/user.ts", USER),
        ("src/more.ts", USER),
        ("src/a.ts", own.as_str()),
        ("src/b.ts", other.as_str()),
    ];
    let found = messages("ranked", &files);
    assert!(
        found[0].contains("of `es-toolkit` does, and 1 file of this package imports"),
        "{found:?}"
    );
    assert!(
        found[1].contains("of `lodash` does, and 2 files of this package import that"),
        "{found:?}"
    );
}

#[test]
fn a_library_only_other_java_source_sets_use_is_not_suggested() {
    let body = "class A { private boolean isBlank(String a) { return a == null || a.isBlank(); } }";
    let fixed =
        "import static org.apache.commons.lang3.StringUtils.isBlank;\nclass Used { boolean a = isBlank(\"\"); }\n";
    let cases = [
        (
            "src/integrationTest/java/x/Used.java",
            COMMONS,
            "src/main/java/x/A.java",
            0,
        ),
        ("src/jmh/java/x/Used.java", COMMONS, "src/main/java/x/A.java", 0),
        ("src/jmh/java/x/Used.java", COMMONS, "src/jmh/java/x/A.java", 1),
        ("src/main/java/x/Used.java", COMMONS, "src/jmh/java/x/A.java", 1),
        ("src/main/java/x/Used.java", fixed, "src/main/java/x/A.java", 1),
    ];
    for (at, (user, text, file, wanted)) in cases.iter().enumerate() {
        let files = [("build.gradle", ""), (*user, *text), (*file, body)];
        assert_eq!(messages(&format!("sets-{at}"), &files).len(), *wanted, "case {at}");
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
        &[
            ("package.json", MANIFEST),
            ("src/user.test.ts", USER),
            ("src/a.ts", source),
        ],
        &[("package.json", dev), ("src/user.ts", USER), ("src/a.ts", source)],
        &[("package.json", old), ("src/user.ts", USER), ("src/a.ts", source)],
        &[("package.json", one), ("src/user.ts", merge), ("src/a.ts", source)],
        &[
            ("package.json", MANIFEST),
            ("src/user.ts", USER),
            ("b/package.json", "{}"),
            ("b/a.ts", source),
        ],
    ];
    for (at, files) in cases.iter().enumerate() {
        assert_eq!(
            messages(&format!("unused-{at}"), files),
            Vec::<String>::new(),
            "case {at}"
        );
    }
}

#[test]
fn a_package_with_only_that_function_is_enough() {
    let manifest = r#"{"dependencies": {"lodash.escaperegexp": "^4.1.2"}}"#;
    let user = "import escape from 'lodash.escaperegexp';\nexport const one = escape;\n";
    let source = format!("export const quote = (text: string) => {ESCAPE};\n");
    let found = messages(
        "single",
        &[("package.json", manifest), ("src/user.ts", user), ("src/a.ts", &source)],
    );
    assert!(
        found[0].contains("as the function of `lodash.escaperegexp` does"),
        "{found:?}"
    );
}

#[test]
fn a_version_kept_in_a_workspace_catalog_counts_as_recent() {
    let manifest = r#"{"dependencies": {"lodash": "catalog:"}}"#;
    let source = format!("export const quote = (text: string) => {ESCAPE};\n");
    let found = messages(
        "catalog",
        &[("package.json", manifest), ("src/user.ts", USER), ("src/a.ts", &source)],
    );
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
        "private static Boolean isBlank(String value) { return value == null || value.isBlank(); }",
        "private static boolean isBlank(String value) { log(); return value == null || value.isBlank(); }",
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
    let found = messages(
        "spring",
        &[("pom.xml", "<project/>"), ("Used.java", spring), ("A.java", body)],
    );
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("A.java:3 `hasText` tests for text that is not blank, as `StringUtils.hasText` of"),
        "{found:?}"
    );
}
