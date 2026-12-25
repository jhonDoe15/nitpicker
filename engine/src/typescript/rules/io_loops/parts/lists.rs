//! `part-lists.mts`: a value whose items are parts of a list, judged by the name of the helper that made it.
use crate::typescript::rules::effects::tags::words_of;
use crate::typescript::rules::loop_repeats::names::callee_name;
use crate::typescript::rules::support::nodes::{TYPE_WRAPPERS, unwrap};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const MANY_PARTS: [&str; 4] = ["chunks", "chunked", "batches", "batched"];
const ONE_PART: [&str; 2] = ["chunk", "batch"];
const JOINING_VERBS: [&str; 6] = ["merge", "join", "concat", "combine", "flatten", "unchunk"];
const FETCHING_VERBS: [&str; 15] = [
    "get", "fetch", "find", "load", "read", "query", "next", "take", "claim", "receive", "poll", "pull", "dequeue",
    "pop", "current",
];
const LABEL_WORDS: [&str; 12] = [
    "id", "key", "name", "number", "index", "size", "count", "label", "row", "item", "record", "entity",
];

fn words_of_call(node: Node) -> Vec<String> {
    if node.is("CallExpression") {
        words_of(&callee_name(node.node("callee")))
    } else {
        Vec::new()
    }
}

fn has_word(words: &[String], known: &[&str]) -> bool {
    words.iter().any(|word| known.contains(&word.as_str()))
}

/// `isPageIterator`: the whole pages of `octokit.paginate.iterator(...)`.
fn is_page_iterator(call: Node) -> bool {
    let callee = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"));
    callee.is_some_and(|callee| {
        callee_name(Some(callee)) == "iterator" && callee_name(callee.node("object")) == "paginate"
    })
}

fn splits_into_parts(call: Node) -> bool {
    let words = words_of_call(call);
    !has_word(&words, &JOINING_VERBS)
        && (is_page_iterator(call)
            || has_word(&words, &MANY_PARTS)
            || (has_word(&words, &ONE_PART) && !has_word(&words, &FETCHING_VERBS)))
}

/// `makesParts`: a call named like a chunk helper that is given a list, but not one that names a label of the part (`batchId(row)`).
pub fn makes_parts(node: Node) -> bool {
    let words = words_of_call(node);
    let mut ends = words.first().into_iter().chain(words.last());
    !node.nodes("arguments").is_empty()
        && ends.any(|word| MANY_PARTS.contains(&word.as_str()) || ONE_PART.contains(&word.as_str()))
        && !words.last().is_some_and(|word| LABEL_WORDS.contains(&word.as_str()))
}

/// `keptValue`: the (awaited) value of a variable that is never written again.
fn kept_value<'v>(scopes: &Scopes<'_, 'v>, name: Node<'v>) -> Option<Node<'v>> {
    let variable = scopes.variable_by_name(&name.name()?, name.start())?;
    let definitions = scopes.defs(variable);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let rewritten = scopes
        .references(variable)
        .iter()
        .any(|other| other.write && other.identifier != definition.name);
    if definition.kind != DefKind::Variable || rewritten {
        return None;
    }
    let init = unwrap(definition.node.node("init")?, TYPE_WRAPPERS);
    let value = if init.is("AwaitExpression") {
        init.node("argument")?
    } else {
        init
    };
    Some(unwrap(value, TYPE_WRAPPERS))
}

/// `holdsParts`.
pub fn holds_parts<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let target = if node.is("AwaitExpression") {
        node.node("argument")
    } else {
        Some(node)
    };
    let Some(target) = target else { return false };
    if splits_into_parts(target)
        || words_of(&callee_name(Some(target)))
            .last()
            .is_some_and(|word| MANY_PARTS.contains(&word.as_str()))
    {
        return true;
    }
    target.is("Identifier") && kept_value(scopes, target).is_some_and(splits_into_parts)
}
