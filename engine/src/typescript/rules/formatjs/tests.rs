//! The text helpers of the formatjs rules, against what their JavaScript originals answer.
use super::checks::{doubled_space, has_lone_one, js_number};
use super::icu::parse;
use super::jsx_text::decode_entities;
use super::with_hint;

#[test]
fn decodes_the_entities_the_preset_filter_decodes() {
    assert_eq!(decode_entities("&copy; A&NBSP;B &#65;&#x42;&#X43;"), "© A B ABC");
    assert_eq!(
        decode_entities("&unknown; &#99999999; &#x110000; & &;"),
        "&unknown; &#99999999; &#x110000; & &;"
    );
    assert_eq!(decode_entities("&#xD800;x"), "x");
}

#[test]
fn finds_a_one_between_word_boundaries() {
    assert!(has_lone_one("1 item"));
    assert!(has_lone_one("only 1."));
    assert!(!has_lone_one("10 items"));
    assert!(!has_lone_one("x1"));
}

#[test]
fn prints_numbers_as_javascript_does() {
    assert_eq!(js_number(24.0), "24");
    assert_eq!(js_number(1.5), "1.5");
}

#[test]
fn finds_two_spaces_in_a_row() {
    assert!(doubled_space("a \u{a0}b"));
    assert!(!doubled_space("a b c"));
}

#[test]
fn puts_the_hint_after_the_message() {
    assert_eq!(with_hint("Text", ". Hint."), "Text. Hint.");
    assert_eq!(with_hint("Text.", " Hint."), "Text. Hint.");
    assert_eq!(with_hint("Text ", " Hint."), "Text. Hint.");
}

#[test]
fn reads_the_offset_and_the_options_of_a_plural() {
    let elements = parse("{n, plural, offset:2 =0 {none} other {# more}}", false).expect("parses");
    let plural = elements.first().expect("one element");
    assert_eq!(plural.choices().len(), 2);
    assert!(matches!(plural, super::icu::Element::Plural { offset, .. } if *offset == 2.0));
}
