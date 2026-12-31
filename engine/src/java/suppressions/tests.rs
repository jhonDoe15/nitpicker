use super::Names;
use super::found::suppressions;
use super::views::{unescaped, views};
use std::collections::HashSet;

fn found(source: &str) -> Vec<(&'static str, usize, String)> {
    let names = Names {
        suppressible: HashSet::from(["DeadException".to_string()]),
        accepted: HashSet::from(["PMD.SpringDataNativeQuery".to_string()]),
    };
    suppressions(source, &names)
        .into_iter()
        .map(|suppression| (suppression.tool, suppression.line, suppression.found))
        .collect()
}

#[test]
fn each_tool_owns_its_annotation_and_comments_and_strings_do_not_count() {
    let source = concat!(
        "class A {\n",
        "  // @SuppressWarnings(\"PMD\")\n",
        "  String quoted = \"@SuppressFBWarnings\";\n",
        "  @SuppressWarnings({\"PMD.UnusedPrivateField\", \"DeadException\"})\n",
        "  int a;\n",
        "  @SuppressFBWarnings(value = \"EI\", justification = \"copied\")\n",
        "  void b() {}\n",
        "}\n",
    );
    assert_eq!(
        found(source),
        [
            ("pmd", 4, "\"PMD.UnusedPrivateField\"".to_string()),
            ("errorprone", 4, "\"DeadException\"".to_string()),
            ("spotbugs", 6, "\"EI\"".to_string()),
        ]
    );
}

#[test]
fn the_native_query_marker_is_accepted_on_a_method_only() {
    let marker = "@SuppressWarnings(\"PMD.SpringDataNativeQuery\")\n";
    assert_eq!(found(&format!("{marker}List<A> find(String name);")), []);
    assert_eq!(found(&format!("{marker}interface A {{}}")).len(), 1);
}

#[test]
fn an_escape_reads_as_its_character() {
    assert_eq!(unescaped(r"\u0040A \uuD83D\uDE00"), "@A \u{1f600}");
    assert_eq!(unescaped(r"\uD83D x"), "\u{fffd} x");
}

#[test]
fn a_blanked_character_leaves_one_space_per_utf16_unit_and_keeps_offsets() {
    let source = "a(\"é😀\"); // é";
    let views = views(source);
    assert_eq!(views.code.len(), source.len());
    assert_eq!(views.without_comments.len(), source.len());
    assert_eq!(views.code.replace('\u{1}', ""), "a(\"   \");     ");
}

#[test]
fn an_unclosed_annotation_reads_without_its_last_utf16_unit() {
    assert_eq!(found("@SuppressWarnings(x"), []);
    assert_eq!(found("@SuppressWarnings(x1")[0].2, "a constant expression");
    assert_eq!(found("@SuppressWarnings(\u{1f600}")[0].2, "a constant expression");
}

#[test]
fn a_line_is_trimmed_as_javascript_trims_it() {
    let key = |line: &str| {
        let names = Names {
            suppressible: HashSet::new(),
            accepted: HashSet::new(),
        };
        suppressions(line, &names)[0].key.clone()
    };
    let bare = "@SuppressWarnings(\"PMD\")";
    assert_eq!(key(&format!("\u{a0}\u{feff}{bare}")), key(bare));
    assert_ne!(key(&format!("\u{85}{bare}")), key(bare));
}
