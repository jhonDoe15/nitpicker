//! `no-depth-only-worklist`: a worklist loop bounded only by a depth limit, with no set of visited items. Ported from
//! `no-depth-only-worklist.mts`.
use super::loops::{Worklist, calls_off_list, is_loop, worklist_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const RULE: &str = "no-depth-only-worklist";
const MESSAGE: &str = "This worklist is bounded only by a depth limit and remembers nothing it has expanded. A depth limit bounds how long one path is, not how many paths there are: when items share children (a graph, not a tree), each item is expanded once per path that reaches it, so the work grows as the fan-out to the power of the depth and can run out of memory. Keep a Set of the items already expanded and skip an item that is in it.";
const RELATIONS: [&str; 4] = ["<", "<=", ">", ">="];
const MARKS: [&str; 4] = ["has", "add", "set", "includes"];
const NESTING: [&str; 7] = [
    "ForOfStatement",
    "ForInStatement",
    "ForStatement",
    "WhileStatement",
    "DoWhileStatement",
    "ArrowFunctionExpression",
    "FunctionExpression",
];
const DEPTH_WORDS: [&str; 4] = ["depth", "level", "hops", "distance"];

/// `/depth|level|hops|distance/iu`: case folding of `/iu` also takes the long s for an s.
fn is_depth_name(name: &str) -> bool {
    let folded: String = name
        .chars()
        .map(|character| {
            if character == 'ſ' {
                's'
            } else {
                character.to_ascii_lowercase()
            }
        })
        .collect();
    DEPTH_WORDS.iter().any(|word| folded.contains(word))
}

fn loop_names(loop_node: Node) -> HashSet<String> {
    loop_node
        .descendants()
        .into_iter()
        .filter(|node| node.is("VariableDeclarator"))
        .filter_map(|node| node.node("id"))
        .flat_map(|node| node.descendants())
        .filter(|node| node.is("Identifier"))
        .filter_map(|node| name_of(Some(node)))
        .collect()
}

fn is_depth_side(node: Node, local: &HashSet<String>) -> bool {
    if node.is("MemberExpression") {
        return name_of(node.node("property")).is_some_and(|name| is_depth_name(&name));
    }
    name_of(Some(node)).is_some_and(|name| is_depth_name(&name) && local.contains(&name))
}

fn checks_depth(worklist: &Worklist) -> bool {
    let local = loop_names(worklist.loop_node);
    worklist.loop_node.descendants().into_iter().any(|node| {
        let operator = node.text("operator");
        node.is("BinaryExpression")
            && operator.is_some_and(|operator| RELATIONS.contains(&operator.as_ref()))
            && [node.node("left"), node.node("right")]
                .into_iter()
                .flatten()
                .any(|side| is_depth_side(side, &local))
    })
}

fn is_nested(push: Node, loop_node: Node) -> bool {
    push.ancestors()
        .take_while(|node| *node != loop_node)
        .any(|node| NESTING.contains(&node.kind()))
}

fn appends_many(worklist: &Worklist) -> bool {
    worklist.pushes.len() > 1
        || worklist.pushes.iter().any(|push| {
            let arguments = push.nodes("arguments");
            arguments.len() > 1
                || arguments.iter().any(|argument| argument.is("SpreadElement"))
                || is_nested(*push, worklist.loop_node)
        })
}

fn marks_items(worklist: &Worklist) -> bool {
    let Some(body) = worklist.loop_node.node("body") else {
        return false;
    };
    let assigns_true = body.descendants().into_iter().any(|node| {
        node.is("AssignmentExpression")
            && node.node("left").is_some_and(|left| left.is("MemberExpression"))
            && node.node("right").is_some_and(|right| {
                right.is("Literal") && right.get("value") == crate::typescript::rules::support::view::Value::Bool(true)
            })
    });
    assigns_true || !calls_off_list(body, &MARKS, &worklist.list).is_empty()
}

fn mentions_children(text: &str) -> bool {
    let word = |character: Option<char>| {
        character.is_some_and(|character| character.is_ascii_alphanumeric() || character == '_')
    };
    for name in [".children", ".childNodes"] {
        let mut from = 0;
        while let Some(at) = text[from..].find(name) {
            let end = from + at + name.len();
            if !word(text[end..].chars().next()) {
                return true;
            }
            from += at + 1;
        }
    }
    ["getChildren(", "forEachChild", "getChildAt("]
        .iter()
        .any(|word| text.contains(word))
}

fn walks_tree(worklist: &Worklist, text: &str) -> bool {
    worklist.pushes.iter().any(|push| {
        let iterables = push
            .ancestors()
            .take_while(|node| *node != worklist.loop_node)
            .filter(|node| node.is("ForOfStatement"))
            .filter_map(|node| node.node("right"));
        std::iter::once(*push)
            .chain(iterables)
            .any(|node| mentions_children(&text[node.start() as usize..node.end() as usize]))
    })
}

pub fn no_depth_only_worklist(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| is_loop(*node)) {
        let Some(worklist) = worklist_of(node) else { continue };
        if appends_many(&worklist) && checks_depth(&worklist) && !marks_items(&worklist) && !walks_tree(&worklist, text)
        {
            found.push(node);
        }
    }
    for node in found {
        context.report_range(RULE, node.start(), Some(node.end()), MESSAGE.to_string());
    }
}
