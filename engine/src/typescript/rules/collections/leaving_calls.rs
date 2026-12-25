//! `leavesItsLoops`: a call in a branch that always leaves every loop around it, so it runs at most once however
//! many items there are.
use super::loops::{Site, enclosing_loop};
use crate::typescript::rules::signatures::is_function;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::writes::retry_loops::is_loop;
use std::cell::RefCell;

enum Exit<'v> {
    Function,
    Jump(Node<'v>),
}

fn is_jump(node: Node) -> bool {
    node.is("BreakStatement") || node.is("ContinueStatement")
}

fn is_target_of(jump: Node, node: Node) -> bool {
    if let Some(label) = jump.node("label") {
        return node.is("LabeledStatement") && node.node("label").and_then(|own| own.name()) == label.name();
    }
    is_loop(node) || (jump.is("BreakStatement") && node.is("SwitchStatement"))
}

fn jump_target<'v>(jump: Node<'v>) -> Option<Node<'v>> {
    jump.ancestors().find(|ancestor| is_target_of(jump, *ancestor))
}

/// The jumps of the file with what each one leaves, by node index.
struct Leaps(Vec<(u32, u32)>);

fn jumps_out_of(statement: Node) -> bool {
    let view = statement.view;
    let leaps = view.memo(|view| {
        let target = |jump: Node| jump_target(jump).map(|target| (jump.index, target.index));
        Leaps(view.nodes().filter(|node| is_jump(*node)).filter_map(target).collect())
    });
    leaps
        .0
        .iter()
        .any(|(jump, target)| statement.contains(view.at(*jump)) && !statement.contains(view.at(*target)))
}

fn ends_function(statement: Option<Node>) -> bool {
    let Some(statement) = statement else { return false };
    match statement.kind() {
        "ReturnStatement" | "ThrowStatement" => true,
        "BlockStatement" => matches!(exit_among(&statement.nodes("body")), Some(Exit::Function)),
        "IfStatement" => ends_function(statement.node("consequent")) && ends_function(statement.node("alternate")),
        _ => false,
    }
}

fn exit_among<'v>(statements: &[Node<'v>]) -> Option<Exit<'v>> {
    for statement in statements {
        if ends_function(Some(*statement)) {
            return Some(Exit::Function);
        }
        if is_jump(*statement) {
            return Some(Exit::Jump(*statement));
        }
        if jumps_out_of(*statement) {
            return None;
        }
    }
    None
}

/// The node and the statements that run after it in the same list.
fn from_here(node: Node) -> Vec<Node> {
    let siblings = match node.parent() {
        Some(parent) if parent.is("BlockStatement") => parent.nodes("body"),
        Some(parent) if parent.is("SwitchCase") && parent.node("test") != Some(node) => parent.nodes("consequent"),
        _ => Vec::new(),
    };
    let following = siblings.into_iter().skip_while(|sibling| *sibling != node).skip(1);
    std::iter::once(node).chain(following).collect()
}

fn exit_after<'v>(node: Node<'v>, lp: Node<'v>) -> Option<Exit<'v>> {
    std::iter::once(node)
        .chain(node.ancestors())
        .take_while(|step| *step != lp)
        .find_map(|step| exit_among(&from_here(step)))
}

/// `isCaughtInLoop`: the `catch` of a `try` that itself runs in a loop gets the error, and the loop may go on.
fn is_caught_in_loop(node: Node) -> bool {
    let catches = |ancestor: Node| {
        let handler = ancestor.node("handler").filter(|_| {
            ancestor.is("TryStatement") && ancestor.node("block").is_some_and(|block| block.contains(node))
        });
        handler.is_some_and(|handler| !ends_function(handler.node("body")))
    };
    let mut caught = false;
    for ancestor in node.ancestors().take_while(|ancestor| !is_function(*ancestor)) {
        caught |= catches(ancestor);
        if caught && is_loop(ancestor) {
            return true;
        }
    }
    false
}

/// `runsOnce`: no loop or iteration callback is around the node, also not around the functions it is in.
fn runs_once(node: Node, types: &RefCell<Types>) -> Option<bool> {
    if enclosing_loop(node, types)?.is_some() {
        return Some(false);
    }
    node.ancestors()
        .find(|ancestor| is_function(*ancestor))
        .map_or(Some(true), |around| runs_once(around, types))
}

fn outermost_loop<'v>(lp: Node<'v>, types: &RefCell<Types>) -> Option<Node<'v>> {
    match enclosing_loop(lp, types)? {
        Some(Site::Loop(outer)) => outermost_loop(outer, types),
        _ => Some(lp),
    }
}

fn leaves(node: Node, types: &RefCell<Types>) -> Option<bool> {
    let Some(Site::Loop(lp)) = enclosing_loop(node, types)? else {
        return runs_once(node, types);
    };
    match exit_after(node, lp) {
        Some(Exit::Function) => runs_once(outermost_loop(lp, types)?, types),
        Some(Exit::Jump(jump)) if jump.is("BreakStatement") => {
            jump_target(jump).map_or(Some(false), |target| leaves(target, types))
        }
        _ => Some(false),
    }
}

/// `leavesItsLoops`; `None` when the compiler refused.
pub fn leaves_its_loops(node: Node, types: &RefCell<Types>) -> Option<bool> {
    if is_caught_in_loop(node) {
        Some(false)
    } else {
        leaves(node, types)
    }
}
