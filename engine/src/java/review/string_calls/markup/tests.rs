use super::names::{constants, enum_values, literals};
use super::safe::Safe;
use crate::java::review::source::{Source, Span};
use crate::java::review::string_calls::names::Names;

fn sorted(names: Names<'_>) -> Vec<&str> {
    let mut names: Vec<&str> = names.into_iter().collect();
    names.sort_unstable();
    names
}

fn is_safe(text: &str, kotlin: bool) -> bool {
    let source = Source::read(text, kotlin);
    Safe::read(&source).is_value(&source, Span::new(0, source.len()))
}

#[test]
fn takes_foreign_constants_and_class_names_as_safe() {
    let java = [
        "Limits.MAX_SIZE",
        "Page.class.getSimpleName()",
        "items.size()",
        "escapeHtml(text)",
        "12",
        "\"x\"",
        "'c'",
    ];
    assert!(java.iter().all(|value| is_safe(value, false)));
    assert!(is_safe("Page::class.simpleName", true));
    let unsafe_values = ["Limits.max", "page.name", "page.name()", "text"];
    assert!(!unsafe_values.iter().any(|value| is_safe(value, false)));
    assert!(!is_safe("\"$text\"", true));
}

#[test]
fn takes_names_in_capitals_that_are_no_parameter_as_constants() {
    let cases: [(&str, bool, &[&str]); 8] = [
        ("String LIMIT = x;", false, &["LIMIT"]),
        ("void f(String LIMIT, int n) { g(LIMIT); }", false, &[]),
        ("run(LIMIT -> g(LIMIT));", false, &["LIMIT"]),
        ("fun f(LIMIT: String, OTHER: Int)", true, &[]),
        ("val LIMIT: String = x", true, &["LIMIT"]),
        ("f(a, LIMIT: String)", true, &[]),
        ("return LIMIT;", false, &["LIMIT"]),
        ("val a = \"$LIMIT $name\"", true, &["LIMIT"]),
    ];
    for (text, kotlin, expected) in cases {
        assert_eq!(sorted(constants(&Source::read(text, kotlin))), expected, "{text}");
    }
}

#[test]
fn takes_names_that_only_hold_plain_strings_as_literals() {
    let cases: [(&str, bool, &[&str]); 18] = [
        ("String a = \"x\";", false, &["a"]),
        ("String a = \"x\";\na = f();", false, &[]),
        ("String a = \"x\";\na += \"y\";", false, &[]),
        ("this.a = \"x\";", false, &["a"]),
        ("o.a = f();", false, &[]),
        ("void f(String a) { }", false, &[]),
        ("x -> g(x)", false, &[]),
        ("val a = \"x\"", true, &["a"]),
        ("val a: String = f()", true, &[]),
        ("val a: String\nf(a)", true, &[]),
        ("val a = \"x\" + b", true, &[]),
        ("val a = \"x\"\nf()", true, &["a"]),
        ("val a = \"$b\"", true, &[]),
        ("String a = \"x\" + b;", false, &[]),
        ("List<String> a;\nString[] b;", false, &[]),
        ("String a = \"x\"", false, &[]),
        ("a = \"x\"", true, &["a"]),
        ("for (a in b)", true, &[]),
    ];
    for (text, kotlin, expected) in cases {
        assert_eq!(sorted(literals(&Source::read(text, kotlin))), expected, "{text}");
    }
}

#[test]
fn takes_names_of_an_enum_type_unless_it_writes_its_own_text() {
    let cases: [(&str, bool, &[&str]); 8] = [
        ("enum Color { RED }\nvoid f(Color c) { }", false, &["c"]),
        ("enum Color { RED }\nvoid f(Color c, Size c) { }", false, &[]),
        ("enum class Color { RED }\nfun f(c: Color)", true, &["c"]),
        (
            "enum Color { RED }\nString toString() { }\nvoid f(Color c) { }",
            false,
            &[],
        ),
        ("void f(String c) { }", false, &[]),
        ("enum Color", true, &[]),
        ("toString() { }\nenum Color { }\nvoid f(Color c) { }", false, &["c"]),
        ("enum { }\nvoid f(Color c) { }", false, &[]),
    ];
    for (text, kotlin, expected) in cases {
        assert_eq!(sorted(enum_values(&Source::read(text, kotlin))), expected, "{text}");
    }
}

#[test]
fn reports_only_templates_that_name_a_value() {
    let count = |code: &str| {
        let text = format!("fun cell(name: String) = \"<td>{code}</td>\"");
        super::rows("A.kt", &Source::read(&text, true)).len()
    };
    assert_eq!(count("${name}"), 1);
    assert_eq!(count("$name"), 1);
    assert_eq!(count("${\"&nbsp;\"}"), 0);
    assert_eq!(count("${1 + 2}"), 0);
}
