use super::affixes::boundaries::initializer;
use super::calls::{calls_of, condition_end, last_name, short, statement_start};
use super::words::{head_word, initials, normalized, words};
use crate::java::review::source::{At, Source, Span};

fn at(source: &Source, word: &str) -> At {
    source.find(0, |text| text == word).expect("the word")
}

#[test]
fn finds_the_name_of_what_an_expression_gives() {
    let cases = [
        ("host.name()", Some("name")),
        ("()", None),
        ("names[0]", None),
        ("x(", Some("x")),
        ("a)", None),
    ];
    for (text, name) in cases {
        let source = Source::read(text, false);
        assert_eq!(last_name(&source, Span::new(0, source.len())), name, "{text}");
    }
}

#[test]
fn reads_what_a_method_is_called_on() {
    let cases = [
        (".trim()", "trim", Some("")),
        ("trim()", "trim", None),
        ("a[0]?.b(c)?.trim()", "trim", Some("[0]?.b(c)")),
        ("(a + b).trim()", "trim", Some("(a+b)")),
        ("x = \"a\".trim()", "trim", Some("\"a\"")),
    ];
    for (text, name, expected) in cases {
        let source = Source::read(text, true);
        let calls = calls_of(&source);
        let call = calls.iter().find(|call| call.name == name).expect("a call");
        let receiver = call.receiver.map(|receiver| source.joined(receiver));
        assert_eq!(receiver.as_deref(), expected, "{text}");
    }
}

#[test]
fn bounds_a_statement_and_a_condition() {
    let source = Source::read("void f() { first(); second(x) { } }", false);
    let (first, second) = (at(&source, "first"), at(&source, "second"));
    assert_eq!(statement_start(&source, second), second);
    assert_eq!(statement_start(&source, first), first);
    assert_eq!(condition_end(&source, second), second + 4);
    assert_eq!(condition_end(&Source::read("a && b", false), 0), 3);
}

#[test]
fn reads_an_initializer_up_to_the_end_of_an_unfinished_file() {
    let source = Source::read("String root = base + \"/\"", false);
    let value = initializer(&source, "root").expect("a value");
    assert_eq!(source.joined(value), "base+\"/\"");
}

#[test]
fn splits_names_into_words() {
    assert_eq!(words("getHTTPServer_name2Go"), ["get", "http", "server", "name2", "go"]);
    assert_eq!(words("_base--dir "), ["base", "dir"]);
    assert_eq!(head_word("userIds"), "id");
    assert_eq!(head_word("name_"), "");
    assert_eq!(initials("TimeToLive"), "ttl");
    assert_eq!(normalized("Time_Unit$"), "timeunit");
}

#[test]
fn cuts_a_long_text_after_forty_characters() {
    assert_eq!(short(&"é".repeat(40)), "é".repeat(40));
    assert_eq!(short(&"é".repeat(41)), format!("{}...", "é".repeat(40)));
}
