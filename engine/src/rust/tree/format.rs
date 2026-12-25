//! Format strings: which macros take one and where, and the locals a format string reads.
//! `{name}`, and a `width$` or `precision$` in a spec, read the local `name` unless the macro
//! names an argument so; the tree holds each such read as an `identifier` in the field `capture`,
//! below the `string_content` it sits in.
use super::Builder;

/// Where a macro's format string is among its plain arguments, for the macros `shapes` reads as
/// a list.
pub(super) enum Format {
    /// At this place: `format!` at 0, `write!` and `assert!` at 1, `assert_eq!` at 2.
    At(usize),
    /// The first string literal: the message of a `log` or `tracing` event, after its fields.
    First,
    /// None: a `tracing` span's name is not a format string.
    Off,
}

/// How a macro named `name` takes a format string, for the macros whose arguments are format
/// arguments or fields.
pub(super) fn family(name: &str) -> Option<Format> {
    match name {
        "format" | "format_args" | "print" | "println" | "eprint" | "eprintln" | "panic" | "unreachable" | "todo"
        | "unimplemented" => Some(Format::At(0)),
        "write" | "writeln" | "assert" | "debug_assert" => Some(Format::At(1)),
        "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => Some(Format::At(2)),
        "trace" | "debug" | "info" | "warn" | "error" | "event" | "log" => Some(Format::First),
        "span" | "trace_span" | "debug_span" | "info_span" | "warn_span" | "error_span" => Some(Format::Off),
        _ => None,
    }
}

/// Whether a letter can be part of a name.
fn letter(letter: char) -> bool {
    letter == '_' || letter.is_alphanumeric()
}

/// Whether a word is a name a format string can capture.
fn identifier(word: &str) -> bool {
    let first = word
        .chars()
        .next()
        .is_some_and(|first| first == '_' || first.is_alphabetic());
    first && word != "_" && word.chars().all(letter)
}

/// The `width$` and `precision$` names of a format spec, with their offsets in it.
fn spec_names(spec: &str) -> impl Iterator<Item = (usize, &str)> {
    spec.match_indices('$').filter_map(move |(dollar, _)| {
        let before = spec[..dollar].trim_end_matches(letter);
        let name = spec[before.len()..dollar].trim_start_matches(|at: char| at.is_ascii_digit());
        identifier(name).then_some((dollar - name.len(), name))
    })
}

/// The names a piece of format string reads, with their offsets in it; `{{` is a brace.
fn names(text: &str) -> Vec<(usize, &str)> {
    let mut found = Vec::new();
    let mut rest = 0;
    while let Some(open) = text[rest..].find('{').map(|at| rest + at) {
        if text[open + 1..].starts_with('{') {
            rest = open + 2;
            continue;
        }
        let Some(close) = text[open..].find('}').map(|at| open + at) else {
            break;
        };
        let inner = &text[open + 1..close];
        let (argument, spec) = inner.split_once(':').unwrap_or((inner, ""));
        found.extend(identifier(argument).then_some((open + 1, argument)));
        let spec_at = close - spec.len();
        found.extend(spec_names(spec).map(|(at, name)| (spec_at + at, name)));
        rest = close + 1;
    }
    found
}

impl<'s> Builder<'s> {
    /// The locals the format string text `content` reads, added below it as `capture`s.
    pub(super) fn captures(&mut self, content: u32) {
        let text: &'s str = self.text;
        let (start, end) = (self.nodes[content as usize].start, self.nodes[content as usize].end);
        let named = self.format.clone().unwrap_or_default();
        let reads = names(text.get(start..end).unwrap_or_default());
        for (at, name) in reads {
            if !named.iter().any(|other| other == name) {
                let read = (start + at, start + at + name.len());
                self.push("identifier", Some("capture"), read, content);
            }
        }
    }
}
