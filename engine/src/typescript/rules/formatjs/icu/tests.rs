use super::{Element, Format, parse};

fn error(message: &str) -> String {
    parse(message, false).expect_err("the message does not parse")
}

fn literal(text: &str) -> Element {
    Element::Literal(text.to_string())
}

#[test]
fn reads_arguments_tags_and_choices() {
    let parsed = parse(
        "Hi {name}, <b>{count, plural, offset:1 =0 {none} one {# item} other {# items}}</b>",
        false,
    );
    let plural = Element::Plural {
        name: "count".into(),
        options: vec![
            ("=0".into(), vec![literal("none")]),
            ("one".into(), vec![Element::Pound, literal(" item")]),
            ("other".into(), vec![Element::Pound, literal(" items")]),
        ],
        offset: 1.0,
    };
    let expected = vec![
        literal("Hi "),
        Element::Argument("name".into()),
        literal(", "),
        Element::Tag {
            name: "b".into(),
            children: vec![plural],
        },
    ];
    assert_eq!(parsed, Ok(expected));
}

#[test]
fn reads_formatted_arguments_and_quotes() {
    let parsed = parse(
        "{a, number} {b, date, short} {c, time, ::Hm} it''s '{literal}' <br/>",
        false,
    );
    let expected = vec![
        Element::Formatted {
            kind: Format::Number,
            name: "a".into(),
            styled: false,
        },
        literal(" "),
        Element::Formatted {
            kind: Format::Date,
            name: "b".into(),
            styled: true,
        },
        literal(" "),
        Element::Formatted {
            kind: Format::Time,
            name: "c".into(),
            styled: true,
        },
        literal(" it's {literal} "),
        literal("<br/>"),
    ];
    assert_eq!(parsed, Ok(expected));
}

#[test]
fn keeps_tags_as_text_when_told_to_ignore_them() {
    assert_eq!(parse("a <b>c", true), Ok(vec![literal("a <b>c")]));
    assert_eq!(error("a <b>c"), "UNCLOSED_TAG");
}

#[test]
fn names_each_syntax_error_by_its_kind() {
    let cases = [
        ("{", "EXPECT_ARGUMENT_CLOSING_BRACE"),
        ("{}", "EMPTY_ARGUMENT"),
        ("{a!}", "MALFORMED_ARGUMENT"),
        ("{a,}", "EXPECT_ARGUMENT_TYPE"),
        ("{a, foo}", "INVALID_ARGUMENT_TYPE"),
        ("{a, number, }", "EXPECT_ARGUMENT_STYLE"),
        ("{a, number, 'x}", "UNCLOSED_QUOTE_IN_ARGUMENT_STYLE"),
        ("{a, select}", "EXPECT_SELECT_ARGUMENT_OPTIONS"),
        ("{a, plural, offset}", "EXPECT_PLURAL_ARGUMENT_OFFSET_VALUE"),
        ("{a, plural, offset: x}", "EXPECT_PLURAL_ARGUMENT_OFFSET_VALUE"),
        ("{a, select, }", "EXPECT_SELECT_ARGUMENT_SELECTOR"),
        ("{a, plural, =x {b} other {c}}", "EXPECT_PLURAL_ARGUMENT_SELECTOR"),
        ("{a, select, x}", "EXPECT_SELECT_ARGUMENT_SELECTOR_FRAGMENT"),
        ("{a, plural, one}", "EXPECT_PLURAL_ARGUMENT_SELECTOR_FRAGMENT"),
        (
            "{a, plural, one {b} one {c} other {d}}",
            "DUPLICATE_PLURAL_ARGUMENT_SELECTOR",
        ),
        (
            "{a, select, x {b} x {c} other {d}}",
            "DUPLICATE_SELECT_ARGUMENT_SELECTOR",
        ),
        ("{a, plural, one {b}}", "MISSING_OTHER_CLAUSE"),
        ("<b!>x</b!>", "INVALID_TAG"),
        ("<b>x</i>", "UNMATCHED_CLOSING_TAG"),
        ("x</b>", "UNMATCHED_CLOSING_TAG"),
        ("<b>x</1>", "INVALID_TAG"),
        ("{a, number, ::}", "INVALID_NUMBER_SKELETON"),
        ("{a, number, ::currency/}", "INVALID_NUMBER_SKELETON"),
        ("{a, date, ::}", "EXPECT_DATE_TIME_SKELETON"),
        (
            "{a, plural, offset:99999999999999999 other {b}}",
            "INVALID_PLURAL_ARGUMENT_OFFSET_VALUE",
        ),
    ];
    for (message, kind) in cases {
        assert_eq!(error(message), kind, "{message}");
    }
}

#[test]
fn passes_on_what_the_skeleton_checks_throw() {
    let cases = [
        (
            "{a, number, ::integer-width/#0}",
            "We currently do not support maximum integer digits",
        ),
        (
            "{a, number, ::integer-width/00}",
            "We currently do not support exact integer digits",
        ),
        (
            "{a, number, ::integer-width/a/b}",
            "integer-width stems only accept a single optional option",
        ),
        (
            "{a, number, ::unit}",
            "Cannot read properties of undefined (reading 'replace')",
        ),
        (
            "{a, number, ::.00/a/b}",
            "Fraction-precision stems only accept a single optional option",
        ),
        (
            "{a, number, ::.00/##}",
            "Cannot read properties of undefined (reading '0')",
        ),
        (
            "{a, number, ::+}",
            "Cannot read properties of undefined (reading 'length')",
        ),
        ("{a, number, ::E+!x}", "Malformed concise eng/scientific notation"),
        (
            "{a, date, ::YYYY}",
            "`Y/u/U/r` (year) patterns are not supported, use `y` instead",
        ),
        ("{a, date, ::eee}", "`e..eee` (weekday) patterns are not supported"),
        (
            "{a, time, ::v}",
            "`Z/O/v/V/X/x` (timeZone) patterns are not supported, use `z` instead",
        ),
    ];
    for (message, thrown) in cases {
        assert_eq!(error(message), thrown, "{message}");
    }
    for accepted in [
        "{a, number, ::integer-width/*000 .00## @@# E+?00 unit/meter}",
        "{a, date, ::yyyyMMMd 'w'}",
        "{a, date, ::eeee}",
    ] {
        assert!(parse(accepted, false).is_ok(), "{accepted}");
    }
}

#[test]
fn lists_choices_with_array_index_keys_first() {
    let parsed = parse("{a, select, x {1} 2 {2} 0 {3} other {4}}", false).expect("parses");
    let keys: Vec<&str> = parsed[0].choices().iter().map(|(key, _)| key.as_str()).collect();
    assert_eq!(keys, ["0", "2", "x", "other"]);
}
