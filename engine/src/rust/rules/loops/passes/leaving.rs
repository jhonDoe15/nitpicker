//! Whether a loop comes back to a place in it: a `return` or `break` that always follows ends the loop there, and a
//! `break` hands the question to the loop around it.
use crate::rust::rules::support::{LOOPS, View, callee, declaration, receiver};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Leave {
    Function,
    /// The loop that a `break` ends: the one with the label, or the innermost.
    Loop(u32),
}

/// Macros and functions after which the function does not go on.
pub const STOPS: &[&str] = &["panic", "bail", "unreachable", "todo", "unimplemented"];
pub const EXITS: &[&str] = &["exit", "abort", "resume_unwind"];

/// The innermost loop that runs a node on each pass: its body or condition, a closure in them included. The
/// collection a `for` walks is read once, so a node there belongs to the loops around that `for`.
pub fn enclosing_loop(view: &View, node: u32) -> Option<u32> {
    let mut at = node;
    while let Some(outer) = view.parent(at).filter(|outer| view.kind(*outer) != "function_item") {
        let walked_once = view.kind(outer) == "for_expression" && view.nodes[at as usize].field == Some("value");
        if LOOPS.contains(&view.kind(outer)) && !walked_once {
            return Some(outer);
        }
        at = outer;
    }
    None
}

fn label<'f>(view: &View<'f>, node: u32) -> Option<&'f str> {
    let parts = view.children(node).iter();
    parts
        .copied()
        .find(|part| view.kind(*part) == "label")
        .map(|label| view.text(label).trim_end_matches(':'))
}

/// The loop that a `break` or `continue` is about: the one with the label, or the innermost.
pub fn loop_of(view: &View, exit: u32) -> Option<u32> {
    let mut around = enclosing_loop(view, exit);
    let Some(name) = label(view, exit) else { return around };
    while let Some(pass) = around.filter(|pass| label(view, *pass) != Some(name)) {
        around = enclosing_loop(view, pass);
    }
    around
}

fn broken(view: &View, exit: u32) -> Option<Leave> {
    loop_of(view, exit).map(Leave::Loop)
}

fn weaker(left: Leave, right: Leave) -> Option<Leave> {
    match (left, right) {
        (Leave::Function, other) | (other, Leave::Function) => Some(other),
        (Leave::Loop(one), Leave::Loop(other)) => (one == other).then_some(left),
    }
}

fn all(view: &View, branches: impl Iterator<Item = Option<u32>>) -> Option<Leave> {
    let mut found = None;
    for branch in branches {
        let leave = leaves(view, branch?)?;
        found = Some(found.map_or(Some(leave), |found| weaker(found, leave))?);
    }
    found
}

/// The functions and methods of the file with this name.
pub fn functions(view: &View, name: &str) -> Vec<u32> {
    if !view.file.text.contains(&format!("fn {name}")) {
        return Vec::new();
    }
    let named = |item: &u32| view.field(*item, "name").is_some_and(|other| view.text(other) == name);
    let items = view.all().filter(|node| view.kind(*node) == "function_item");
    items.filter(named).collect()
}

/// Whether a call never comes back: a function of the file that returns `!`, or the `exit` and `abort` of `process`
/// when the file has no own.
fn never_returns(view: &View, call: u32) -> bool {
    let name = callee(view, call).unwrap_or_default();
    let on = receiver(view, call);
    if on.is_some_and(|on| view.text(on) != "self") || !EXITS.contains(&name) && !view.file.text.contains("-> !") {
        return false;
    }
    let written = view.field(call, "function");
    let path = written.map(|written| view.text(written)).unwrap_or_default();
    let own = functions(view, name);
    let gives_nothing = |item: &u32| {
        view.field(*item, "return_type")
            .is_some_and(|given| view.text(given) == "!")
    };
    if path.contains("process::") || own.is_empty() {
        let is_known = path == name && declaration(view, call, name).is_none() || path.contains("process::");
        return EXITS.contains(&name) && on.is_none() && is_known;
    }
    own.iter().all(gives_nothing) && declaration(view, call, name).is_none()
}

/// How a statement or expression leaves on every path through it; nothing when a path goes on.
pub fn leaves(view: &View, node: u32) -> Option<Leave> {
    match view.kind(node) {
        "return_expression" => Some(Leave::Function),
        "break_expression" => broken(view, node),
        "macro_invocation" => {
            let name = view
                .field(node, "macro")
                .map(|name| view.text(name))
                .unwrap_or_default();
            STOPS
                .contains(&name.rsplit("::").next().unwrap_or(name))
                .then_some(Leave::Function)
        }
        "call_expression" => never_returns(view, node).then_some(Leave::Function),
        "expression_statement" | "else_clause" => leaves(view, *view.children(node).first()?),
        "block" => after(view, view.children(node)),
        "if_expression" => all(
            view,
            ["consequence", "alternative"]
                .into_iter()
                .map(|part| view.field(node, part)),
        ),
        "match_expression" => {
            let arms = view
                .children(view.field(node, "body")?)
                .iter()
                .filter(|arm| view.kind(**arm) == "match_arm");
            all(view, arms.map(|arm| view.field(*arm, "value")))
        }
        _ => None,
    }
}

/// Whether the statement can start the next pass of a loop.
pub fn goes_on(view: &View, statement: u32) -> bool {
    view.below(statement)
        .any(|node| view.kind(node) == "continue_expression")
}

/// How the statements leave, when none of them can start the next pass before.
fn after(view: &View, statements: &[u32]) -> Option<Leave> {
    for statement in statements {
        if let Some(leave) = leaves(view, *statement) {
            return Some(leave);
        }
        if goes_on(view, *statement) {
            return None;
        }
    }
    None
}

/// The innermost loop whose next pass can run the node again: a loop that always ends after it is passed over.
pub fn repeating_loop(view: &View, node: u32) -> Option<u32> {
    let mut start = node;
    loop {
        let pass = enclosing_loop(view, start)?;
        match exit_after(view, start, pass) {
            Some(Leave::Function) => return None,
            Some(Leave::Loop(ended)) => start = ended,
            None => return Some(pass),
        }
    }
}

/// How the code after the node leaves the pass, on every path from it.
fn exit_after(view: &View, node: u32, pass: u32) -> Option<Leave> {
    let mut at = node;
    while let Some(outer) = view.parent(at).filter(|outer| *outer != pass) {
        match view.kind(outer) {
            "closure_expression" | "async_block" => return None,
            "return_expression" => return Some(Leave::Function),
            "break_expression" => return broken(view, outer),
            "block" => {
                let later: Vec<u32> = view
                    .children(outer)
                    .iter()
                    .copied()
                    .skip_while(|part| *part != at)
                    .skip(1)
                    .collect();
                if let Some(leave) = after(view, &later) {
                    return Some(leave);
                }
                if later.iter().any(|statement| goes_on(view, *statement)) {
                    return None;
                }
            }
            _ => {}
        }
        at = outer;
    }
    None
}
