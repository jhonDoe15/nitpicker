mod followed;
mod steady;

use super::super::byte_slice::UncheckedByteSlice;
use crate::rust::rules::{lines, messages};

fn reported(source: &str) -> Vec<&str> {
    let text: Vec<&str> = source.lines().collect();
    lines(&UncheckedByteSlice, "src/a.rs", source)
        .into_iter()
        .map(|line| text[line - 1].trim())
        .collect()
}

#[test]
fn a_name_bound_anew_to_a_list_is_no_text() {
    let source = r#"
fn folders(from: &str) {
    let last = &from[..from.len() - 1];
    let from: Vec<&str> = from.split('/').collect();
    drop(&from[..from.len() - 1]);
    let from = from.iter().collect::<Vec<_>>();
    drop(&from[..from.len() - 2]);
}
"#;
    assert_eq!(reported(source), ["let last = &from[..from.len() - 1];"]);
}

#[test]
fn a_last_character_that_was_read_can_be_cut_off() {
    let source = r#"
fn number(digits: &str) -> Option<&str> {
    match digits.chars().last()? {
        'f' | 'F' => Some(&digits[..digits.len() - 1]),
        'é' => Some(&digits[..digits.len() - 1 /* accent */]),
        'x' => Some(&digits[..digits.len() - 2]),
        _ => None,
    }
}
fn conditions(text: &str, other: &str) {
    if text.chars().last() == Some('/') { drop(&text[..text.len() - 1]); }
    if let Some('/' | '.') = text.chars().next_back() { drop(&text[..text.len() - 1]); }
    if other.chars().last() == Some('/') { drop(&text[..text.len() - 1 /* other */]); }
    if text.chars().last() != Some('/') { drop(&text[..text.len() - 1 /* unequal */]); }
}
fn wide(text: &str, first: char) {
    if let Some(last) = text.chars().last().filter(|last| last.is_alphabetic()) {
        drop(&text[..text.len() - last.len_utf8()]);
        drop(&text[..text.len() - first.len_utf8()]);
    }
}
fn trimmed(text: &str, other: &str) {
    let digits = text.len() - text.trim_end_matches(|letter: char| letter.is_ascii_digit()).len();
    drop(&text[..text.len() - digits]);
    let digits = other.len() - other.trim_end_matches('0').len();
    drop(&text[..text.len() - digits /* other */]);
}
"#;
    assert_eq!(
        reported(source),
        [
            "'é' => Some(&digits[..digits.len() - 1 /* accent */]),",
            "'x' => Some(&digits[..digits.len() - 2]),",
            "if other.chars().last() == Some('/') { drop(&text[..text.len() - 1 /* other */]); }",
            "if text.chars().last() != Some('/') { drop(&text[..text.len() - 1 /* unequal */]); }",
            "drop(&text[..text.len() - first.len_utf8()]);",
            "drop(&text[..text.len() - digits /* other */]);",
        ]
    );
}

#[test]
fn an_offset_moves_by_the_width_of_the_character_at_it() {
    let source = r#"
fn copied(text: &str, out: &mut String) {
    let mut at = 0;
    while at < text.len() {
        let width = text[at..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&text[at..at + width]);
        let fixed = 1;
        out.push_str(&text[at..at + fixed]);
        let count = text[at..].chars().count();
        out.push_str(&text[at..at + count]);
        at += width;
    }
}
fn paired(text: &str, first: char) {
    for (at, letter) in text.char_indices() {
        let width = letter.len_utf8();
        drop(&text[at..at + width]);
        let wide = first.len_utf8();
        drop(&text[at..at + wide]);
    }
}
fn of_another(text: &str, mut start: usize) {
    let start = text.find('a').unwrap_or(0);
    let lower = text.to_lowercase();
    for (at, letter) in lower.char_indices() {
        let width = letter.len_utf8();
        drop(&text[at + width..text.len()]);
    }
    let last = text[start..].chars().last().map_or(0, char::len_utf8);
    drop(&text[start..start + last]);
}
fn moved(text: &str) {
    let mut at = 0;
    let width = text[at..].chars().next().map_or(1, char::len_utf8);
    at += 1;
    drop(&text[at..at + width]);
}
fn cut_twice(text: &str) {
    if text.chars().last() == Some('x') {
        let text = &text[..text.len() - 1];
        let text = &text[..text.len() - 1 /* again */];
        drop(text);
    }
}
fn matched(text: &str, pattern: &Regex, at: usize) -> bool {
    let at = text.find('a').unwrap_or(at);
    let Some(found) = pattern.find(&text[at..]) else { return false };
    let other = pattern.find(text);
    text[at + found.end()..].is_empty() || text[at + other.end()..].is_empty()
}
"#;
    assert_eq!(
        reported(source),
        [
            "out.push_str(&text[at..at + fixed]);",
            "out.push_str(&text[at..at + count]);",
            "drop(&text[at..at + wide]);",
            "drop(&text[at + width..text.len()]);",
            "drop(&text[start..start + last]);",
            "drop(&text[at..at + width]);",
            "let text = &text[..text.len() - 1 /* again */];",
            "text[at + found.end()..].is_empty() || text[at + other.end()..].is_empty()",
        ]
    );
}

#[test]
fn a_prefix_that_the_text_was_tested_for_is_whole() {
    let source = r#"
fn nested(class: &str, package: &str) -> String {
    if !class.starts_with(&format!("{package}.")) { return String::new(); }
    class[package.len() + 1..].to_string()
}
fn too_far(class: &str, package: &str) -> String {
    if !class.starts_with(&format!("{package}.")) { return String::new(); }
    class[package.len() + 2..].to_string()
}
fn accent(class: &str, package: &str) -> String {
    if !class.starts_with(&format!("{package}é")) { return String::new(); }
    class[package.len() + 1..].to_string() + "accent"
}
fn untested(class: &str, package: &str) -> String {
    class[package.len() + 1..].to_string() + "untested"
}
fn later(class: &str, package: &str) -> String {
    if class.starts_with(&format!("{package}.")) && !class.is_empty() { return class[package.len() + 1..].to_string(); }
    class[package.len() + 1..].to_string() + "later"
}
fn passed_over(classes: &[&str], package: &str) {
    for class in classes {
        if !class.starts_with(&format!("{package}.")) { continue; }
        drop(&class[package.len() + 1..]);
    }
}
fn text_before(class: &str, package: &str) -> String {
    if class.starts_with(&format!("--{package}.")) { class[package.len() + 1..].to_string() } else { String::new() }
}
"#;
    assert_eq!(
        reported(source),
        [
            "class[package.len() + 2..].to_string()",
            "class[package.len() + 1..].to_string() + \"accent\"",
            "class[package.len() + 1..].to_string() + \"untested\"",
            "class[package.len() + 1..].to_string() + \"later\"",
            "if class.starts_with(&format!(\"--{package}.\")) { class[package.len() + 1..].to_string() } else { String::new() }",
        ]
    );
}

#[test]
fn a_character_matched_by_an_arm_is_as_wide_as_the_arm_says() {
    let source = r#"
fn quoted(text: &str, quote: char) -> Option<&str> {
    let mut chars = text.char_indices().skip(1);
    while let Some((at, c)) = chars.next() {
        match c {
            '\'' if quote == '\'' => return Some(&text[at + 1..]),
            '"' if quote == '"' => return Some(&text[at + 1..]),
            c if c == quote => return Some(&text[at + 1 /* any */..]),
            _ => {}
        }
    }
    None
}
fn bytes(text: &str) {
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'.' => drop(&text[at + 1..]),
            b'/' => drop(&text[at + 2..]),
            _ => {}
        }
        at += 1;
    }
}
"#;
    assert_eq!(
        reported(source),
        [
            "c if c == quote => return Some(&text[at + 1 /* any */..]),",
            "b'/' => drop(&text[at + 2..]),"
        ]
    );
}

const HELPERS: &str = r#"
fn word_after(text: &str, at: usize) -> bool {
    text[at..].starts_with('a')
}
fn searched(text: &str, pattern: &Regex) -> bool {
    pattern.find_iter(text).any(|found| word_after(text, found.end()))
}
fn alone(text: &str, (start, end): (usize, usize)) -> bool {
    text[..start].is_empty() && text[end..].is_empty()
}
fn ranged(text: &str, node: Node) -> bool {
    alone(text, (node.start_byte(), node.end_byte()))
}
"#;

#[test]
fn a_private_function_is_judged_by_what_its_callers_pass() {
    assert_eq!(reported(HELPERS), [""; 0]);
    let unknown = format!(
        "{HELPERS}fn cut(text: &str) -> bool {{\n    let at = text.find('b').unwrap_or(0);\n    word_after(text, at + 3)\n}}\nfn cut_end(text: &str, end: usize) -> bool {{\n    alone(&text, (0, end - 1))\n}}\n"
    );
    assert_eq!(
        reported(&unknown),
        ["word_after(text, at + 3)", "alone(&text, (0, end - 1))"]
    );
    let found = messages(&UncheckedByteSlice, &unknown);
    assert!(
        found[0].starts_with("`word_after(text, at + 3)` passes `at + 3` (an offset plus a count)"),
        "{}",
        found[0]
    );
    assert!(found[0].contains("in `text[at..]`"), "{}", found[0]);
}

#[test]
fn a_function_that_others_can_call_is_judged_by_itself() {
    let slice = ["text[at..].starts_with('a')"];
    assert_eq!(
        reported(&HELPERS.replacen("fn word", "pub fn word", 1)),
        slice,
        "public"
    );
    assert_eq!(
        reported(&HELPERS.replacen("fn word", "pub(crate) fn word", 1)),
        slice,
        "of the crate"
    );
    assert_eq!(
        reported(&format!("{HELPERS}const TEST: Test = word_after;\n")),
        slice,
        "handed on"
    );
    assert_eq!(
        reported(&HELPERS.replace("word_after(text, found", "other(text, found")),
        slice,
        "never called"
    );
    assert_eq!(
        reported(&format!("mod child;\n{HELPERS}"))[..1],
        slice,
        "called from a child file"
    );
    assert_eq!(
        reported(&format!("#[cfg(test)]\nmod tests;\n{HELPERS}")),
        [""; 0],
        "only tests in a child file"
    );
    let of_trait = "impl Cut for Cutter {\n    fn cut(&self, text: &str, at: usize) {\n        drop(&text[at..]);\n    }\n}\nfn run(cutter: Cutter) {\n    cutter.cut(\"a\", 0);\n}\n";
    assert_eq!(reported(of_trait), ["drop(&text[at..]);"], "of a trait");
    let own = of_trait.replace("Cut for ", "");
    assert_eq!(reported(&own), [""; 0], "method");
    assert_eq!(
        reported(&own.replace("\"a\", 0", "\"a\", from - 1")),
        ["cutter.cut(\"a\", from - 1);"],
        "method cut wrongly"
    );
}

#[test]
fn an_offset_that_no_caller_proves_keeps_the_slice_reported() {
    let cut = "fn cut(text: &str, max: usize) -> &str { &text[..max] }\n";
    for given in ["80", "LIMIT", "text.len() / 2", "text.len().min(80)", "end", "step"] {
        let source = format!(
            "{cut}pub fn title(text: &str) -> &str {{\n    let at = text.find('b').unwrap_or(0);\n    let step = at * 2;\n    let end = other(at);\n    cut(text, {given})\n}}\n"
        );
        assert_eq!(reported(&source), [cut.trim()], "{given}");
    }
    for given in ["0", "text.len()", "at", "end", "next"] {
        let source = format!(
            "{cut}pub fn title(text: &str) -> &str {{\n    let at = text.find('b').unwrap_or(0);\n    let end = at + 1;\n    let mut next = 0;\n    while next < end {{\n        next += text[next..].chars().next().map_or(1, char::len_utf8);\n    }}\n    cut(text, {given})\n}}\n"
        );
        assert_eq!(reported(&source), [""; 0], "{given}");
    }
}

#[test]
fn functions_that_call_each_other_are_judged_in_a_moment() {
    let steps: String = (0..60)
        .map(|at| {
            format!(
                "fn f{}(text: &str, at: usize) {{ f{at}(text, at); f{at}(text, at); }}\n",
                at + 1
            )
        })
        .collect();
    let source = format!(
        "fn f0(text: &str, at: usize) {{ drop(&text[at..]); f60(text, at); }}\n{steps}fn run(text: &str) {{ f60(text, 0); }}\n"
    );
    let started = std::time::Instant::now();
    assert_eq!(reported(&source), [""; 0]);
    let counted = source.replace("f60(text, 0)", "f60(text, end + 1)");
    assert_eq!(reported(&counted).len(), 1);
    assert!(started.elapsed().as_secs() < 2, "took {:?}", started.elapsed());
}

#[test]
fn a_step_that_reads_past_the_byte_it_just_matched_is_safe() {
    let source = r#"
fn string_end(text: &str, index: usize) -> usize {
    let bytes = text.as_bytes();
    let mut at = index;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 1 + text[at + 1..].chars().next().map_or(1, char::len_utf8),
            b'"' => { at += 2; drop(&text[at + 1..]); }
            _ => at += 1,
        }
    }
    at
}
"#;
    assert_eq!(reported(source), ["b'\"' => { at += 2; drop(&text[at + 1..]); }"]);
}
