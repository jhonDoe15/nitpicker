use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($text).expect("a valid pattern"));
    };
}

pattern!(
    HTML_TAG,
    concat!(
        r"(?i)</?(?:p|br|ul|ol|li|b|i|u|em|strong|code|a|h[1-6]|table|thead|tbody|tr|td|th|div|span|",
        r"blockquote|dl|dt|dd|sup|sub|tt|hr|img|small|big|caption)(?-u:\b)[^>\n]{0,200}>"
    )
);
pattern!(PRE_TAG, r"(?i)<(/?)pre(?-u:\b)[^>\n]{0,200}>");
pattern!(
    LIST_TAG,
    r"(?i)<(/?)(?:ul|ol)(?-u:\b)[^>\n]{0,200}>|<li(?-u:\b)[^>\n]{0,200}>"
);
pattern!(LIST_BOUNDARY_TAG, r"(?i)<(/?)(?:ul|ol)(?-u:\b)[^>\n]{0,200}>");
pattern!(ITEM_TAG, r"(?i)^<li(?-u:\b)");
pattern!(CODE_SPAN, r"(?i)\{@(?:code|literal)(?-u:\b)(?:[^{}]|\{[^{}]*\})*\}");
pattern!(ENTITY, r"&#?[A-Za-z0-9_]+;");
pattern!(MARKER, r"^\s*\*+");
pattern!(BULLET_PREFIX, r"^(?:[-*+•]|[0-9]+[.)])\s");
pattern!(TAG_START, r"^@[A-Za-z]");

struct State {
    inside_pre: bool,
    list_depth: usize,
    closed_lists: HashSet<usize>,
}

#[derive(Clone, Copy)]
struct Segment<'a> {
    text: &'a str,
    masked: &'a str,
    at: usize,
}

impl<'a> Segment<'a> {
    fn within(self, from: usize, to: usize) -> Segment<'a> {
        Segment {
            text: &self.text[from..to],
            masked: &self.masked[from..to],
            at: self.at + from,
        }
    }
}

fn formatted_prose(text: &str, as_list: bool) -> String {
    let plain = HTML_TAG.replace_all(text, " ");
    let plain = ENTITY.replace_all(&plain, " ");
    let trimmed = plain.trim();
    if !as_list || trimmed.is_empty() || BULLET_PREFIX.is_match(trimmed) || TAG_START.is_match(trimmed) {
        return plain.into_owned();
    }
    format!("- {trimmed}")
}

fn masked_code_spans(text: &str) -> String {
    let mut masked = text.as_bytes().to_vec();
    for span in CODE_SPAN.find_iter(text) {
        for byte in &mut masked[span.range()] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    }
    String::from_utf8(masked).expect("whole characters are masked")
}

fn closed_list_starts(masked: &str) -> HashSet<usize> {
    let mut open = Vec::new();
    let mut closed = HashSet::new();
    for found in LIST_BOUNDARY_TAG.captures_iter(masked) {
        if found.get(1).is_some_and(|slash| !slash.is_empty()) {
            closed.extend(open.pop());
        } else {
            open.extend(found.get(0).map(|tag| tag.start()));
        }
    }
    closed
}

fn list_lines(segment: Segment, state: &mut State, lines: &mut Vec<String>) {
    let (mut start, mut in_item) = (0, false);
    for found in LIST_TAG.captures_iter(segment.masked) {
        let Some(tag) = found.get(0) else { continue };
        lines.push(formatted_prose(
            &segment.text[start..tag.start()],
            state.list_depth > 0 || in_item,
        ));
        let closing = found.get(1).is_some_and(|slash| !slash.is_empty());
        in_item = !closing && ITEM_TAG.is_match(tag.as_str());
        if closing {
            state.list_depth = state.list_depth.saturating_sub(1);
        } else if !in_item && state.closed_lists.contains(&(segment.at + tag.start())) {
            state.list_depth += 1;
        }
        start = tag.end();
    }
    lines.push(formatted_prose(&segment.text[start..], state.list_depth > 0 || in_item));
}

fn section_lines(piece: Segment, state: &mut State, lines: &mut Vec<String>) {
    if state.inside_pre {
        lines.push(piece.text.to_owned());
    } else {
        list_lines(piece, state, lines);
    }
}

fn pre_lines(line: Segment, state: &mut State, lines: &mut Vec<String>) {
    let mut start = 0;
    for found in PRE_TAG.captures_iter(line.masked) {
        let Some(tag) = found.get(0) else { continue };
        let closing = found.get(1).is_some_and(|slash| !slash.is_empty());
        if closing == state.inside_pre {
            section_lines(line.within(start, tag.start()), state, lines);
            lines.push("```".to_owned());
            state.inside_pre = !state.inside_pre;
            start = tag.end();
        }
    }
    section_lines(line.within(start, line.text.len()), state, lines);
}

/// The text of a `/** */` comment with its HTML turned into the Markdown the description is counted in.
pub fn javadoc_text(text: &str) -> String {
    let joined: Vec<String> = text
        .split('\n')
        .map(|raw| MARKER.replace(raw, "").into_owned())
        .collect();
    let joined = joined.join("\n");
    let masked = masked_code_spans(&joined);
    let mut state = State {
        inside_pre: false,
        list_depth: 0,
        closed_lists: closed_list_starts(&masked),
    };
    let mut lines = Vec::new();
    let mut at = 0;
    for line in joined.split('\n') {
        let segment = Segment {
            text: line,
            masked: &masked[at..at + line.len()],
            at,
        };
        at += line.len() + 1;
        pre_lines(segment, &mut state, &mut lines);
    }
    lines.join("\n")
}
