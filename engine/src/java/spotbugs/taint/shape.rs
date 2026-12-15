//! Closed evidence that a regular expression runs in time linear in its input (#4047). The JavaScript backtracking
//! check only builds attacks from one character set and models one match attempt, so its silence alone proves
//! nothing: a nested repetition of a unit of two or more characters (`((ab)+)*`) backtracks without it noticing,
//! and an unanchored pattern a `find()` retries from every start costs a pass per start. REDOS drops a pattern only
//! when this module also finds its shape safe and the site anchored.
//!
//! Safe: every repetition (`*`, `+`, `{n,}`, `{n,m}` with m > 1) that holds an unbounded repetition is delimited,
//! its body a sequence whose first or last element is one mandatory character or class that nothing else in the
//! body can match; no repetition wraps another repetition, alone or in a group of its own; no repeated group
//! holds an alternation; and in every sequence, of two unbounded repetitions in turn, either both repeat a single
//! character or class (the check's own ground) or a mandatory delimiter at the end of the first or the start of the
//! second is a character nothing between and in the other can match, so the split between them is fixed. A
//! lookaround, or anything this module does not parse, leaves the pattern undecided and reported.
//!
//! Anchored: `String.matches`, or a pattern whose text starts with `^` outside any alternation.

use super::pattern::{Chars, Item, Node, parse};

/// Whether the pattern's shape is safe as the module doc says; `None` when it cannot tell.
pub fn delimited(text: &str) -> Option<bool> {
    let top = parse(text)?;
    if top.iter().any(|alternative| looks(alternative)) {
        return None;
    }
    Some(top.iter().all(|alternative| sound(alternative)))
}

/// Whether the pattern text starts with `^` outside any alternation, so a `find()` tries one start only.
pub fn anchored(text: &str) -> bool {
    parse(text).is_some_and(|top| {
        top.len() == 1 && top[0].first().is_some_and(|first| matches!(first.node, Node::Anchor(true)) && first.min == 1)
    })
}

fn looks(items: &[Item]) -> bool {
    items.iter().any(|item| match &item.node {
        Node::Look => true,
        Node::Group(alternatives) => alternatives.iter().any(|alternative| looks(alternative)),
        _ => false,
    })
}

fn repeated(item: &Item) -> bool {
    item.max.is_none_or(|max| max > 1)
}

fn unbounded(items: &[Item]) -> bool {
    items.iter().any(|item| {
        item.max.is_none() || matches!(&item.node, Node::Group(alternatives) if alternatives.iter().any(|alternative| unbounded(alternative)))
    })
}

fn chars(items: &[Item]) -> Chars {
    items.iter().fold(Chars::default(), |found, item| {
        found.union(match &item.node {
            Node::Set(set) => *set,
            Node::Group(alternatives) => alternatives.iter().fold(Chars::default(), |all, alternative| all.union(chars(alternative))),
            Node::Anchor(_) | Node::Look => Chars::default(),
        })
    })
}

/// A sequence without the plain one-alternative groups that only wrap it.
fn core(mut items: &[Item]) -> &[Item] {
    while let [Item { node: Node::Group(alternatives), min: 1, max: Some(1) }] = items {
        match alternatives.as_slice() {
            [only] => items = only,
            _ => break,
        }
    }
    items
}

/// The set of one mandatory character or class.
fn single(item: &Item) -> Option<Chars> {
    match item.node {
        Node::Set(set) if item.min == 1 && item.max == Some(1) => Some(set),
        _ => None,
    }
}

/// Whether the body starts or ends with a mandatory character or class nothing else in it matches.
fn fenced(body: &[Item]) -> bool {
    let body = core(body);
    let fence = |at: usize, rest: &[Item]| body.get(at).and_then(single).is_some_and(|set| set.disjoint(chars(rest)));
    body.len() > 1 && (fence(0, &body[1..]) || fence(body.len() - 1, &body[..body.len() - 1]))
}

/// The mandatory character or class at the start or the end of what an item repeats.
fn edge(item: &Item, last: bool) -> Option<Chars> {
    match &item.node {
        Node::Set(set) => Some(*set),
        Node::Group(alternatives) if alternatives.len() == 1 => {
            let body = core(&alternatives[0]);
            if last { body.last() } else { body.first() }.and_then(single)
        }
        _ => None,
    }
}

fn sound(items: &[Item]) -> bool {
    for item in items {
        let Node::Group(alternatives) = &item.node else { continue };
        if repeated(item) {
            let [body] = alternatives.as_slice() else { return false };
            let body = core(body);
            if matches!(body, [only] if repeated(only)) || unbounded(body) && !fenced(body) {
                return false;
            }
        }
        if !alternatives.iter().all(|alternative| sound(alternative)) {
            return false;
        }
    }
    let open: Vec<usize> = (0..items.len()).filter(|at| items[*at].max.is_none()).collect();
    open.windows(2).all(|pair| {
        let (first, second) = (&items[pair[0]], &items[pair[1]]);
        let sets = matches!(first.node, Node::Set(_)) && matches!(second.node, Node::Set(_));
        let after = edge(first, true).is_some_and(|set| set.disjoint(chars(&items[pair[0] + 1..=pair[1]])));
        let before = edge(second, false).is_some_and(|set| set.disjoint(chars(&items[pair[0]..pair[1]])));
        sets || after || before
    })
}

#[cfg(test)]
mod tests {
    use super::{anchored, delimited};

    #[test]
    fn only_delimited_nesting_is_safe() {
        let safe = [
            "^([a-z]{1,8}(?:-[0-9]+)?/)+[A-Z]+$",
            "^[A-F]+(?::[A-F]+)*$",
            "^(#[0-9]+;)*[0-9]+$",
            r"(x[a]+)+",
            r"^[\d\w]+\t(?<tag>;[^;\-]+)+\x2E\u002e.$",
            "a{2}b{3,}",
            "(ab)|c+",
        ];
        for text in safe {
            assert_eq!(delimited(text), Some(true), "{text}");
        }
        let unsafe_shapes = [
            "^((ab)+)*(ab)+$",
            "^((?:[a-z][0-9])+)*(?:[a-z][0-9])+$",
            "^((ab)*)+$",
            r"^(([a-z]+\.)+)+$",
            "^(?:(?:-[a-z]+)+)+$",
            r"^([a-z.]+\.)+[a-z]+$",
            "^(q[0-9a-z]*)+$",
            "^(a|ab)+$",
            "^(ab)+(ab)+$",
            "^[a-z]+(?:x[a-z]+)*$",
            "((ab)+){3}",
        ];
        for text in unsafe_shapes {
            assert_eq!(delimited(text), Some(false), "{text}");
        }
        for text in ["(?=a)(b+;)+", "(?<!a)b", "(a", "a{2", "[a-z", r"\q", "a)"] {
            assert_eq!(delimited(text), None, "{text}");
        }
    }

    #[test]
    fn a_leading_caret_outside_alternation_anchors() {
        assert!(anchored("^(#[0-9]+;)*$"));
        assert!(!anchored("(#[0-9]+;)*[0-9]+"));
        assert!(!anchored("^a|b"));
        assert!(!anchored("x^"));
        assert!(!anchored("(a"));
    }
}
