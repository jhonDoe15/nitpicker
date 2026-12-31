//! The values of literals; the TypeScript tests beside the message hold the cases of the rule.
use super::values::{Literal, initializer_value, token_value};

fn number(text: &str, negated: bool, kotlin: bool) -> Option<f64> {
    match token_value(text, negated, kotlin)? {
        Literal::Number(value) => Some(value),
        Literal::Text(_) => None,
    }
}

fn text(text: &str, negated: bool, kotlin: bool) -> Option<&str> {
    match token_value(text, negated, kotlin)? {
        Literal::Text(value) => Some(value),
        Literal::Number(_) => None,
    }
}

#[test]
fn numbers_are_read_in_every_notation() {
    let java = |text: &str| number(text, false, false);
    assert_eq!(java("0x1F"), Some(31.0));
    assert_eq!(java("0b101L"), Some(5.0));
    assert_eq!(java("017L"), Some(15.0));
    assert_eq!(java("089"), Some(89.0));
    assert_eq!(java("0L"), Some(0.0));
    assert_eq!(java("2.5e3f"), Some(2500.0));
    assert_eq!(java(".5"), Some(0.5));
    assert_eq!(java("1."), Some(1.0));
    assert_eq!(number("017", false, true), Some(17.0));
    assert_eq!(number("1_000.5", true, false), Some(-1000.5));
}

#[test]
fn malformed_numbers_and_names_have_no_value() {
    for text in ["limit", "0x", "0b2", "1e", "1.2.3", "."] {
        assert_eq!(number(text, false, false), None, "{text}");
    }
}

#[test]
fn only_plain_strings_have_a_value() {
    assert_eq!(text("\"eu\"", false, false), Some("eu"));
    assert_eq!(text("\"$region\"", false, false), Some("$region"));
    assert_eq!(text("\"$region\"", false, true), None);
    assert_eq!(text("\"eu\"", true, false), None);
    assert_eq!(text("\"\"\"\neu\"\"\"", false, false), None);
    assert_eq!(text("\"", false, false), None);
}

#[test]
fn small_counts_and_short_texts_are_trivial() {
    let trivial = [
        Literal::Number(-10.0),
        Literal::Number(f64::INFINITY),
        Literal::Text("eu"),
        Literal::Text("   "),
    ];
    assert!(trivial.into_iter().all(Literal::is_trivial));
    let telling = [Literal::Number(0.5), Literal::Number(11.0), Literal::Text("eu1")];
    assert!(!telling.into_iter().any(Literal::is_trivial));
}

#[test]
fn an_initializer_is_one_literal_or_a_negated_number() {
    assert!(initializer_value(&["-", "5"], false).is_some());
    assert!(initializer_value(&["40", "+", "2"], false).is_none());
    assert!(initializer_value(&["+", "2"], false).is_none());
    assert!(initializer_value(&[], false).is_none());
}
