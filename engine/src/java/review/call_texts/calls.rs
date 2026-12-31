//! The calls of a file with what stands before their dot, and the parts of an expression.
use crate::java::review::source::{At, Source, Span, is_dot};
use crate::java::tokens::{Kind, Token};
use rustc_hash::FxHashSet;

const SHORT: usize = 40;

pub struct Call<'a> {
    pub name: &'a str,
    pub index: At,
    pub close: At,
    pub line: u32,
    /// What the method is called on, empty when nothing readable stands before the dot.
    pub receiver: Option<Span>,
    pub arguments: Vec<Span>,
}

impl Call<'_> {
    /// The receiver and the argument of a call with one of each.
    pub fn single(&self) -> Option<(Span, Span)> {
        match self.arguments[..] {
            [argument] => Some((self.receiver?, argument)),
            _ => None,
        }
    }

    /// The span from the receiver to the closing bracket.
    pub fn whole(&self) -> Span {
        Span::new(
            self.receiver.map_or(self.index, |receiver| receiver.from),
            self.close + 1,
        )
    }
}

/// Where the part of a receiver that ends at `at` starts.
fn receiver_step(source: &Source, at: At) -> Option<At> {
    let pair = source.partner(at);
    let text = source.text(at);
    if matches!(text, ")" | "]") && pair >= 0 && pair < at {
        let named = text == ")" && source.is_name(pair - 1);
        return Some(if named { pair - 1 } else { pair });
    }
    let word = matches!(source.token(at)?.kind, Kind::Identifier | Kind::String | Kind::Number);
    word.then_some(at)
}

fn receiver_start(source: &Source, dot: At) -> At {
    let mut start = dot;
    let mut at = dot - 1;
    while let Some(found) = receiver_step(source, at) {
        start = found;
        if !is_dot(source.text(start - 1)) {
            break;
        }
        at = start - 2;
    }
    start
}

pub fn calls_of<'a>(source: &Source<'a>) -> Vec<Call<'a>> {
    let calls = (0..source.len()).filter_map(|index| {
        let close = source.partner(index + 1);
        if source.text(index + 1) != "(" || close < 0 || !source.is_name(index) {
            return None;
        }
        let dot = index - 1;
        Some(Call {
            name: source.text(index),
            index,
            close,
            line: source.line(index),
            receiver: is_dot(source.text(dot)).then(|| Span::new(receiver_start(source, dot), dot)),
            arguments: source.split(Span::new(index + 2, close)),
        })
    });
    calls.collect()
}

/// A text cut to the length that a message shows.
pub fn short(text: &str) -> String {
    match text.char_indices().nth(SHORT) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

/// What stands between the quotes of a string that is no text block.
pub fn literal_text<'a>(token: Option<Token<'a>>) -> Option<&'a str> {
    let token = token.filter(|token| token.kind == Kind::String && !token.text.starts_with("\"\"\""))?;
    let mut letters = token.text.chars();
    letters.next();
    letters.next_back();
    Some(letters.as_str())
}

/// The name of what an expression gives: the last variable or method in it.
pub fn last_name<'a>(source: &Source<'a>, span: Span) -> Option<&'a str> {
    let mut index = span.to - 1;
    while index >= span.from {
        if source.is_name(index) {
            return Some(source.text(index));
        }
        index = match source.text(index) {
            ")" => source.partner(index) - 1,
            "(" => index - 1,
            _ => return None,
        };
    }
    None
}

/// The names that the file declares as a `String`.
pub fn string_names<'a>(source: &Source<'a>) -> FxHashSet<&'a str> {
    (0..source.len())
        .filter(|index| source.text(*index) == "String")
        .filter_map(|index| {
            let labelled = source.text(index - 1) == ":" && source.is_name(index - 2);
            if source.is_name(index + 1) {
                Some(source.text(index + 1))
            } else {
                labelled.then(|| source.text(index - 2))
            }
        })
        .collect()
}

pub fn statement_start(source: &Source, from: At) -> At {
    let level = source.opener(from);
    (level + 1..from)
        .rev()
        .find(|index| source.opener(*index) == level && matches!(source.text(*index), ";" | "}"))
        .map_or(level + 1, |end| end + 1)
}

/// The end of the brackets around `from`, or the block or the `;` after it if that comes first.
pub fn condition_end(source: &Source, from: At) -> At {
    let level = source.opener(from);
    (from..source.len())
        .find(|index| {
            *index == source.partner(level)
                || (source.opener(*index) == level && matches!(source.text(*index), ";" | "{"))
        })
        .unwrap_or(source.len())
}
