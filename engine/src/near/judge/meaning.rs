//! When two nodes mean the same: by the item a name is placed in where both have one, else by their value.
use crate::near::tree::Node;

const UNPLACED: char = '?';

fn same_words(left: &str, right: &str) -> bool {
    let same = |(word, other): (&str, &str)| word == other || word.starts_with(UNPLACED) || other.starts_with(UNPLACED);
    left.split(' ').count() == right.split(' ').count() && left.split(' ').zip(right.split(' ')).all(same)
}

pub fn same_meaning(left: &Node, right: &Node) -> bool {
    let (Some(item), Some(other)) = (&left.item, &right.item) else {
        return left.value == right.value;
    };
    item == other || (left.value == right.value && same_words(item, other))
}

fn is_module(segment: &str) -> bool {
    segment.starts_with(|first: char| first.is_ascii_lowercase() || first == '_')
        && segment
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
}

pub(crate) fn own_name<'n>(node: &'n Node) -> &'n str {
    let mut name = node.value.as_deref().unwrap_or("");
    let after_module = |name: &'n str| name.split_once("::").filter(|(module, _)| is_module(module));
    while let Some((_, rest)) = after_module(name).filter(|_| node.is("name")) {
        name = rest;
    }
    name
}

pub fn is_unlike(left: &Node, right: &Node) -> bool {
    let items = left.item.as_ref().zip(right.item.as_ref());
    items.is_some_and(|(item, other)| own_name(left) == own_name(right) && !same_words(item, other))
}
