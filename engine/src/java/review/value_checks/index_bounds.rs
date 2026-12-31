//! `IndexBoundOffByOne`: `index > list.size()` before a read of `list[index]`, which lets `index == size` through.
use super::Found;
use crate::java::review::source::{At, Branch, Frame, Source, Span, is_relation};
use serde_json::json;

struct Pair {
    index: String,
    owner: String,
}

struct Condition<'s, 'a> {
    source: &'s Source<'a>,
    span: Span,
    statement: At,
    branch: Branch,
    /// The method from the condition on.
    text: String,
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

fn joined(source: &Source, span: Span) -> String {
    let mut text = String::new();
    for token in source.slice(span) {
        if text.ends_with(is_word) && token.text.starts_with(is_word) {
            text.push(' ');
        }
        text.push_str(token.text);
    }
    text
}

fn is_name(text: &str) -> bool {
    !text.is_empty() && text.chars().all(is_word)
}

/// The owner in `owner.size()` and the other names a length goes by.
fn measured(text: &str) -> Option<&str> {
    let (owner, length) = text.rsplit_once('.')?;
    let is_length = matches!(length, "size()" | "length()" | "length" | "size" | "count");
    (is_length && owner.split('.').all(is_name)).then_some(owner)
}

/// The names in `index > owner.size()`, or in the same comparison the other way round.
fn pair_of(text: &str, operator: &str, reversed: &str) -> Option<Pair> {
    let pair = |index: &str, owner: &str| Pair {
        index: index.to_string(),
        owner: owner.to_string(),
    };
    if let Some((left, right)) = text.split_once(operator)
        && let (true, Some(owner)) = (is_name(left), measured(right))
    {
        return Some(pair(left, owner));
    }
    let (left, right) = text.split_once(reversed)?;
    let owner = measured(left)?;
    is_name(right).then(|| pair(right, owner))
}

fn split_on(source: &Source, span: Span, operator: &str) -> Vec<Span> {
    let mut parts = Vec::new();
    let mut start = span.from;
    for index in source.top_level(span) {
        if source.text(index) == operator {
            parts.push(Span::new(start, index));
            start = index + 1;
        }
    }
    parts.push(Span::new(start, span.to));
    parts
}

/// Every place a name stands in a text, inside other names and over itself too.
fn places<'t>(text: &'t str, name: &'t str) -> impl Iterator<Item = usize> + 't {
    let find = move |from: usize| text.get(from..)?.find(name).map(|offset| from + offset);
    std::iter::successors(find(0), move |at| find(at + 1))
}

fn reads(text: &str, pair: &Pair) -> bool {
    places(text, &pair.owner).any(|at| {
        let after = &text[at + pair.owner.len()..];
        let read = [".get(", ".charAt(", ".elementAt(", "["].iter().any(|open| {
            let argument = after
                .strip_prefix(open)
                .and_then(|rest| rest.strip_prefix(pair.index.as_str()));
            argument.is_some_and(|rest| rest.starts_with(if *open == "[" { ']' } else { ')' }))
        });
        read && !text[..at].ends_with(|before| is_word(before) || before == '.')
    })
}

fn starts_with_length(text: &str) -> bool {
    text.strip_prefix('.').is_some_and(|rest| {
        ["size", "length", "count"]
            .iter()
            .any(|length| rest.starts_with(length))
    })
}

/// Whether the text compares the two the strict way, or moves the index.
fn is_checked(text: &str, pair: &Pair) -> bool {
    let Pair { index, owner } = pair;
    let compared = places(text, index).any(|at| {
        let after = &text[at + index.len()..];
        let strict = [">=", "<"].iter().any(|operator| {
            after
                .strip_prefix(operator)
                .and_then(|rest| rest.strip_prefix(owner.as_str()))
                .is_some_and(starts_with_length)
        });
        let assigned = after.strip_prefix('=').is_some_and(|rest| !rest.starts_with('='))
            || ["-=", "+=", "*=", "/=", "++", "--"]
                .iter()
                .any(|operator| after.starts_with(operator));
        let own = !text[..at].ends_with(|before| is_word(before) || before == '.');
        strict || (own && assigned) || text[..at].ends_with("++") || text[..at].ends_with("--")
    });
    compared || is_reverse_checked(text, pair)
}

/// `owner.size() > index` and `owner.size() <= index`.
fn is_reverse_checked(text: &str, Pair { index, owner }: &Pair) -> bool {
    places(text, owner).any(|at| {
        let after = &text[at + owner.len()..];
        [".size()", ".length()", ".length", ".size", ".count"]
            .iter()
            .any(|length| {
                after
                    .strip_prefix(length)
                    .and_then(|rest| rest.strip_prefix("<=").or_else(|| rest.strip_prefix('>')))
                    .is_some_and(|rest| rest.starts_with(index.as_str()))
            })
    })
}

fn branch_of(source: &Source, start: At) -> Branch {
    source.block_branch(start).unwrap_or_else(|| {
        let end = source.statement_stop(start).0;
        Branch {
            span: Span::new(start, end),
            next: if source.text(end) == ";" { end + 1 } else { end },
        }
    })
}

/// What runs when a rejecting condition does not hold: the rest of the block, when its branch leaves that.
fn after_rejection(condition: &Condition) -> String {
    let (source, branch) = (condition.source, &condition.branch);
    let leaves = source.has_text(branch.span, |text| {
        matches!(text, "return" | "throw" | "continue" | "break")
    });
    if source.text(branch.next) == "else" || !leaves {
        return String::new();
    }
    let open = source.opener(condition.statement);
    let end = if open >= 0 { source.partner(open) } else { source.len() };
    joined(source, Span::new(branch.next, end))
}

fn read_condition(condition: &Condition, rejects: bool) -> Vec<Found> {
    let source = condition.source;
    let (operator, reversed, joint) = if rejects { (">", "<", "||") } else { ("<=", ">=", "&&") };
    split_on(source, condition.span, joint)
        .into_iter()
        .filter_map(|part| {
            let pair = pair_of(&joined(source, part), operator, reversed)?;
            if is_checked(&condition.text, &pair) {
                return None;
            }
            let later = joined(source, Span::new(part.to, condition.span.to))
                + &if rejects {
                    after_rejection(condition)
                } else {
                    joined(source, condition.branch.span)
                };
            reads(&later, &pair).then(|| Found {
                line: source.line(part.from),
                name: pair.index,
                more: json!({ "owner": pair.owner, "rejects": rejects }),
            })
        })
        .collect()
}

pub fn find(source: &Source, frame: &Frame) -> Vec<Found> {
    let mut found = Vec::new();
    for statement in frame.body.from..frame.body.to {
        let (open, close) = (statement + 1, source.partner(statement + 1));
        if source.text(statement) != "if" || source.text(open) != "(" || close <= open {
            continue;
        }
        let span = Span::new(open + 1, close);
        if !source.has_text(span, is_relation) {
            continue;
        }
        let condition = Condition {
            source,
            span,
            statement,
            branch: branch_of(source, close + 1),
            text: joined(source, Span::new(open + 1, frame.body.to)),
        };
        found.extend(read_condition(&condition, true));
        found.extend(read_condition(&condition, false));
    }
    found
}
