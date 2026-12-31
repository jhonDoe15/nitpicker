//! Whether a text starts or ends with a character that ends a path segment or a host label.
use super::names::is_separator;
use crate::java::review::call_texts::calls::{last_name, literal_text};
use crate::java::review::source::{At, Source, Span};

const MAX_DEPTH: usize = 6;

fn statement_end(source: &Source, from: At) -> At {
    (from..source.len())
        .find(|index| source.text(*index) == ";" || (source.kotlin && source.starts_line(*index)))
        .unwrap_or(source.len())
}

/// The value that the first declaration of a name in the file gives it.
pub fn initializer(source: &Source, name: &str) -> Option<Span> {
    let declared = (0..source.len()).find(|index| {
        source.text(*index) == name
            && source.text(index + 1) == "="
            && (source.is_name(index - 1) || source.text(index - 1) == ">")
    })?;
    Some(Span::new(declared + 2, statement_end(source, declared + 2)))
}

/// All values that the file assigns to a name.
fn assigned<'s>(source: &'s Source, name: &'s str) -> impl Iterator<Item = Span> + 's {
    (0..source.len())
        .filter(move |index| {
            source.text(*index) == name && matches!(source.text(index + 1), "=" | "+=") && source.text(index - 1) != "."
        })
        .map(|index| Span::new(index + 2, statement_end(source, index + 2)))
}

/// The last argument of a call that joins texts.
fn joined_last(source: &Source, open: At, close: At) -> Option<Span> {
    let last = source.split(Span::new(open + 1, close)).pop();
    last.filter(|_| matches!(source.text(open - 1), "concat" | "join" | "resolve"))
}

pub fn ends_with_boundary(source: &Source, span: Span) -> bool {
    let mut pending = vec![(span, 0)];
    while let Some((span, depth)) = pending.pop() {
        let close = span.to - 1;
        let Some(last) = source.token(close).filter(|_| depth <= MAX_DEPTH) else {
            return true;
        };
        if let Some(text) = literal_text(Some(last)) {
            if text.is_empty() || text.ends_with(|letter| r"/\.:-_@?#=&".contains(letter)) {
                return true;
            }
        } else if last.text == ")" {
            let open = source.partner(close);
            if is_separator(source.text(open - 1)) {
                return true;
            }
            pending.extend(joined_last(source, open, close).map(|last| (last, depth + 1)));
        } else if last_name(source, span).is_some_and(is_separator) {
            return true;
        } else if span.len() == 1 {
            pending.extend(assigned(source, last.text).map(|value| (value, depth + 1)));
        }
    }
    false
}

pub fn starts_with_boundary(source: &Source, span: Span) -> bool {
    literal_text(source.token(span.from)).is_some_and(|text| text.is_empty() || text.starts_with(['.', '@', '/']))
}
