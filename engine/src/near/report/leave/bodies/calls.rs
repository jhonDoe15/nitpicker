//! Bodies that are one call handed on, too little to share unless they chain several.
use super::Match;
use crate::near::tree::{Node, Tree};
use regex::Regex;
use std::sync::LazyLock;

const CALLS_WORTH_SHARING: usize = 3;
const CALLS_OF_A_CHAIN: usize = 6;

static OWN_MEMBER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[a-z][A-Za-z0-9_]*\.)*([A-Za-z0-9_$.]+)#(.+)$").expect("pattern"));
static PLAIN_EXPRESSION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:cast|class|array|new-array|await|!!|dimensions:.*|argument:.*|method_reference:.*)$")
        .expect("pattern")
});

pub(in super::super) fn is_plain_value(node: &Tree) -> bool {
    super::super::super::nodes(node).into_iter().all(|node| {
        let value = node.value.as_deref().unwrap_or("");
        match &*node.kind {
            "name" | "literal" | "this" | "member" | "type" | "call" | "new" | "none" => true,
            "unary" => matches!(value, "?" | "await" | "&" | "&mut" | "*" | "-" | "..."),
            "expression" => PLAIN_EXPRESSION.is_match(value),
            _ => false,
        }
    })
}

fn is_plain_statement(statement: &Node) -> bool {
    matches!(&*statement.kind, "return" | "evaluate" | "throw") && statement.children.iter().all(is_plain_value)
}

fn only_statement(block: Option<&Tree>) -> Option<&Tree> {
    block
        .filter(|block| block.is("block") && block.children.len() == 1)
        .map(|block| &block.children[0])
}

fn guarded(statement: &Tree) -> Option<&Tree> {
    let plain_handler = |handler: &Tree| {
        handler.is("statement")
            && handler.value_is("catch")
            && handler
                .children
                .last()
                .is_some_and(|body| body.children.iter().all(|inner| is_plain_statement(inner)))
    };
    let guard = statement.is("statement") && statement.value_is("try");
    match statement.children.split_first() {
        Some((block, handlers)) if guard && handlers.iter().all(plain_handler) => only_statement(Some(block)),
        _ => Some(statement),
    }
}

fn holds_call(value: &Tree) -> bool {
    let mut layer = value;
    while matches!(&*layer.kind, "unary" | "expression") {
        let Some(inner) = layer.children.last() else {
            break;
        };
        layer = inner;
    }
    layer.is("call") || layer.is("new")
}

fn only_calls(tree: &Tree) -> bool {
    only_statement(tree.children.get(2))
        .and_then(guarded)
        .is_some_and(|passed| is_plain_statement(passed) && passed.children.iter().any(holds_call))
}

fn composes_calls(found: &Match) -> bool {
    let calls = found.pair.map(|side| {
        super::super::super::nodes(&side.unit.tree.children[2])
            .into_iter()
            .filter(|node| node.is("call") || node.is("new"))
            .count()
    });
    if calls.iter().all(|count| *count >= CALLS_OF_A_CHAIN) {
        return true;
    }
    if !calls.iter().all(|count| *count >= CALLS_WORTH_SHARING) {
        return false;
    }
    let mut pair = found.pair;
    pair.sort_by_key(|side| side.side);
    let [here, other] = pair;
    let member = |node: &Node, unit: &super::super::super::Unit| {
        let groups = OWN_MEMBER.captures(node.value.as_deref().unwrap_or(""))?;
        let owner = groups.get(1).expect("group").as_str();
        let own = unit.name.starts_with(&format!("{owner}."));
        own.then(|| groups.get(2).expect("group").as_str().to_owned())
    };
    let of_their_class = found.finding.parameters.iter().all(|hole| {
        let mine = member(&hole.left, here.unit);
        mine.is_some() && mine == member(&hole.right, other.unit)
    });
    found.finding.verdict == "same" || (found.finding.verdict == "parameterizable" && of_their_class)
}

pub(in super::super) fn only_pass_on_call(found: &Match) -> bool {
    found
        .pair
        .iter()
        .all(|side| !side.unit.file.ends_with(".rs") && only_calls(&side.unit.tree))
        && !composes_calls(found)
}
