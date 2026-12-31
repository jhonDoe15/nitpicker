//! The rules as the command runs them. The TypeScript tests beside the messages of each rule hold the cases of the
//! rule; these hold what only the engine side decides: the order of the rows, and which files a rule reads.
use super::{Check, Listed, Part, review};
use serde::Deserialize;
use std::sync::Arc;

fn listed(display: &str, text: &str, part: Part) -> (Listed, Arc<str>) {
    let path = format!("/project/{display}");
    let display = display.to_string();
    let listed = Listed {
        path,
        display,
        part,
        module: 0,
    };
    (listed, Arc::from(text))
}

fn found(files: &[(Listed, Arc<str>)], checks: &[Check]) -> Vec<String> {
    review(files, checks)
        .into_iter()
        .map(|(check, row)| {
            format!(
                "{check:?} {}:{} {}",
                row.file,
                row.line,
                row.data["name"].as_str().expect("a name")
            )
        })
        .collect()
}

const COPIES: &str = "class T {\n@Test void a() { f(1); }\n@Test void b() { f(2); }\n@Test void c() { f(\"x\"); }\n}";
const BOUND: &str = "class A { int f(int start) { return Math.min(start + Integer.MAX_VALUE, 3); } }";

#[test]
fn reads_each_rule_from_its_own_files() {
    let files = [
        listed("T.java", COPIES, Part::Test),
        listed("A.java", BOUND, Part::Main),
        listed("B.java", COPIES, Part::Main),
    ];
    assert_eq!(
        found(&files, &[Check::CopyPastedTest, Check::MaxValueOverflow]),
        ["MaxValueOverflow A.java:1 MAX_VALUE", "CopyPastedTest T.java:4 c"]
    );
    assert!(found(&files, &[Check::WallClockElapsed]).is_empty());
}

#[test]
fn keeps_the_rows_of_a_rule_in_the_order_of_the_files() {
    let files: Vec<_> = (0..40)
        .map(|at| listed(&format!("F{at}.java"), BOUND, Part::Main))
        .collect();
    let expected: Vec<_> = (0..40)
        .map(|at| format!("MaxValueOverflow F{at}.java:1 MAX_VALUE"))
        .collect();
    assert_eq!(found(&files, &[Check::MaxValueOverflow]), expected);
}

#[test]
fn carries_the_largest_number_into_another_file() {
    let files = [
        listed(
            "A.java",
            "class A { void f() { new Page().take(Integer.MAX_VALUE); } }",
            Part::Main,
        ),
        listed(
            "Page.java",
            "class Page { int take(int size) { return Math.min(at + size, end); } }",
            Part::Main,
        ),
    ];
    assert_eq!(
        found(&files, &[Check::MaxValueOverflow]),
        ["MaxValueOverflow Page.java:1 size"]
    );
}

#[test]
fn reads_kotlin_by_the_name_of_the_file() {
    let files = [listed(
        "A.kt",
        "class A { fun f(s: Int) = minOf(s + Int.MAX_VALUE, 3) }",
        Part::Main,
    )];
    assert_eq!(found(&files, &[Check::MaxValueOverflow]).len(), 1);
}

#[test]
fn uses_a_variable_after_a_null_branch_in_a_block_left_open() {
    let files = [listed(
        "A.java",
        "class A { void f(String a) { if (a == null) { log(); } a.b();",
        Part::Main,
    )];
    assert_eq!(
        found(&files, &[Check::NullBranchFallThrough]),
        ["NullBranchFallThrough A.java:1 a"]
    );
}

#[test]
fn reads_a_top_level_kotlin_expression_body_without_failing_on_it() {
    let text = "fun guard(i: Int) = if (i > items.size) throw Bad()\n";
    assert!(found(&[listed("A.kt", text, Part::Main)], &[Check::IndexBoundOffByOne]).is_empty());
}

const CONSTANT: &str = "package shop;\npublic class Limits { public static final String CODE = \"KR-77\"; }";
const COPY: &str = "package shop;\nclass LimitsTest { @Test void a() { eq(Limits.of(), \"KR-77\"); } }";

#[test]
fn reads_copied_constants_from_their_own_parts() {
    let copied = |constants: Part, tests: Part| {
        let files = [
            listed("Limits.java", CONSTANT, constants),
            listed("LimitsTest.java", COPY, tests),
        ];
        review(&files, &[Check::CopiedConstantInTest]).len()
    };
    assert_eq!(copied(Part::Constants, Part::ConstantTests), 1);
    assert_eq!(copied(Part::Main, Part::ConstantTests), 0);
    assert_eq!(copied(Part::Constants, Part::Test), 0);
}

const EVERY_CHECK: [&str; 27] = [
    "CopiedConstantInTest",
    "CopyPastedTest",
    "MaxValueOverflow",
    "UninjectableDelay",
    "NullBranchFallThrough",
    "UncheckedResponseBody",
    "NanOnlyGuard",
    "NegativeCountArgument",
    "IndexBoundOffByOne",
    "BackoffShiftOverflow",
    "WallClockElapsed",
    "SelfRecursion",
    "PatternTranslation",
    "ExpandingReplacement",
    "UnescapedHtmlValue",
    "NullableReturnUse",
    "AffixWithoutBoundary",
    "AffixRemovedByReplace",
    "CaseMismatchedLookup",
    "PreconditionMessageNamesOtherValue",
    "MalformedQueryText",
    "UnpagedListing",
    "UntestedRoundTrip",
    "SpringContextPerMockSet",
    "MutatingMethodInDomain",
    "DelegateSkipsDefaultMethod",
    "HiddenInheritedField",
];

const DENSE: &str = "package a; class A<T> extends B { /** @return null if none */ String f(String path, int n) { \
    if (path == null) return null; String q = \"SELECT a FROM t WHERE a = \" + n; q = null; \
    Objects.requireNonNull(path, \"\u{212A}ind must not be null\"); \
    for (var e : List.of(\"\u{e9}\", 'c')) { s.replaceAll(\"<b>\" + e, f(path.toLowerCase(), n + 1).trim()); } \
    return path.startsWith(this.root) ? x.get(p.toLowerCase()) : \"\"\"\n <p>%s\"\"\".formatted(q); } }";

#[test]
fn reads_a_file_cut_off_anywhere() {
    let checks = EVERY_CHECK.map(|name| Check::deserialize(serde_json::json!(name)).expect("a rule"));
    for (end, _) in DENSE.char_indices() {
        let cut = &DENSE[..end];
        let parts = [
            Part::Main,
            Part::Test,
            Part::Constants,
            Part::ConstantTests,
            Part::RoundTripTests,
            Part::ContextTests,
        ];
        let files: Vec<_> = ["A.java", "A.kt"]
            .iter()
            .flat_map(|name| parts.map(|part| listed(name, cut, part)))
            .collect();
        review(&files, &checks);
    }
}
