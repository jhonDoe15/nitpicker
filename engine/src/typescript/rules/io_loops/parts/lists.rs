//! `part-lists.mts`: a value whose items are parts of a list, judged by the name of the helper that made it.
use crate::typescript::rules::effects::tags::words_of;
use crate::typescript::rules::loop_repeats::names::callee_name;
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MANY_PARTS: [&str; 4] = ["chunks", "chunked", "batches", "batched"];
const ONE_PART: [&str; 2] = ["chunk", "batch"];
const JOINING_VERBS: [&str; 6] = ["merge", "join", "concat", "combine", "flatten", "unchunk"];
const FETCHING_VERBS: [&str; 15] = [
    "get", "fetch", "find", "load", "read", "query", "next", "take", "claim", "receive", "poll", "pull", "dequeue",
    "pop", "current",
];
const LABEL_WORDS: [&str; 8] = ["id", "key", "name", "number", "index", "size", "count", "label"];

fn words_of_call(node: Node) -> Vec<String> {
    if node.is("CallExpression") { words_of(&callee_name(node.node("callee"))) } else { Vec::new() }
}

fn has_word(words: &[String], known: &[&str]) -> bool {
    words.iter().any(|word| known.contains(&word.as_str()))
}

fn splits_into_parts(call: Node) -> bool {
    let words = words_of_call(call);
    !has_word(&words, &JOINING_VERBS)
        && (has_word(&words, &MANY_PARTS) || (has_word(&words, &ONE_PART) && !has_word(&words, &FETCHING_VERBS)))
}

/// `makesParts`: a call named like a chunk helper, but not one that names a label of the part (`batchId(row)`).
pub fn makes_parts(node: Node) -> bool {
    let words = words_of_call(node);
    (has_word(&words, &MANY_PARTS) || has_word(&words, &ONE_PART))
        && !words.last().is_some_and(|word| LABEL_WORDS.contains(&word.as_str()))
}

/// `holdsParts`.
pub fn holds_parts<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let target = if node.is("AwaitExpression") { node.node("argument") } else { Some(node) };
    let Some(target) = target else { return false };
    if splits_into_parts(target)
        || words_of(&callee_name(Some(target))).last().is_some_and(|word| MANY_PARTS.contains(&word.as_str()))
    {
        return true;
    }
    target.is("Identifier") && resolve_constant(scopes, Some(target)).is_some_and(splits_into_parts)
}
