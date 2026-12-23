//! Where hash-ordered items end up: an iterator chain or a loop is followed to the value that keeps their order, and
//! that value to what sees it. Anything the rule cannot read ends the search without a finding, and so does a
//! returned list, which the caller may sort or read as a set: in real code most of them were.
use crate::rust::bindings::base;
use crate::rust::rules::support::{View, arguments, callee, outer_function, receiver};

/// Adapters that keep the items in the order they arrive.
const KEEPS_ORDER: &[&str] = &["map", "filter", "filter_map", "flat_map", "cloned", "copied", "inspect", "map_while"];
/// Types that hold items in the order they were put in.
const ORDERED: &[&str] = &["Vec", "VecDeque", "String"];
/// Macros whose text shows the order of their arguments.
const SHOWS: &[&str] = &["format", "print", "println", "eprint", "eprintln", "write", "writeln", "assert_eq", "assert_ne"];
/// Reads of a collection that do not see its order.
const BLIND: &[&str] = &["len", "is_empty", "contains", "capacity"];

const RETURNED: &str = "are returned in that order";
const SHOWN: &str = "are written or compared in that order";
const JOINED: &str = "are joined into one string in that order";

/// The method call whose receiver is `node`, with its name.
fn next_call<'f>(view: &View<'f>, node: u32) -> Option<(u32, &'f str)> {
    let field = view.parent(node).filter(|parent| view.kind(*parent) == "field_expression")?;
    let function = view.parent(field).filter(|parent| view.kind(*parent) == "generic_function").unwrap_or(field);
    let call = view.parent(function).filter(|call| view.kind(*call) == "call_expression")?;
    Some((call, callee(view, call)?))
}

/// Where the items of a walking call end up, when their order can be seen there.
pub fn of_chain(view: &View, walk: u32) -> Option<&'static str> {
    let mut at = walk;
    loop {
        let (call, name) = next_call(view, at)?;
        if name == "collect" {
            return collected(view, call);
        }
        if !KEEPS_ORDER.contains(&name) {
            return None;
        }
        at = call;
    }
}

/// The type `collect` builds, from its turbofish, the `let` that takes it or the function it ends.
fn collects<'f>(view: &View<'f>, call: u32) -> Option<&'f str> {
    let written = view.field(call, "function").filter(|function| view.kind(*function) == "generic_function");
    let turbofish = written.and_then(|function| view.field(function, "type_arguments")).and_then(|list| view.children(list).first().copied());
    let declared = turbofish.or_else(|| {
        let holder = view.parent(call)?;
        match view.kind(holder) {
            "let_declaration" => view.field(holder, "type"),
            _ if leaves(view, call) => outer_function(view, call).and_then(|function| view.field(function, "return_type")),
            _ => None,
        }
    });
    declared.map(|ty| base(view.text(ty))).filter(|built| ORDERED.contains(built))
}

fn collected(view: &View, call: u32) -> Option<&'static str> {
    if let Some((_, "join" | "concat")) = next_call(view, call) {
        return Some(JOINED);
    }
    let built = collects(view, call)?;
    let holder = view.parent(call)?;
    if view.kind(holder) == "let_declaration" {
        let pattern = view.field(holder, "pattern")?;
        return (view.kind(pattern) == "identifier").then(|| of_name(view, holder, view.text(pattern), built == "String")).flatten();
    }
    (built == "String" && leaves(view, call)).then_some(RETURNED)
}

/// Whether the value of `node` is what its function gives back: the tail of its body or a `return`, perhaps inside
/// `Ok(..)` or `Some(..)`.
fn leaves(view: &View, node: u32) -> bool {
    let Some(parent) = view.parent(node) else { return false };
    match view.kind(parent) {
        "return_expression" => true,
        "block" => view.children(parent).last() == Some(&node) && view.parent(parent).is_some_and(|owner| view.kind(owner) == "function_item"),
        "arguments" => view.parent(parent).is_some_and(|call| matches!(callee(view, call), Some("Ok" | "Some")) && leaves(view, call)),
        _ => false,
    }
}

/// The macro whose arguments hold `node`, by name.
fn shown(view: &View, node: u32) -> bool {
    let mut at = view.parent(node);
    while let Some(outer) = at {
        match view.kind(outer) {
            "macro_invocation" => return view.field(outer, "macro").is_some_and(|name| SHOWS.contains(&base(view.text(name)))),
            "block" | "function_item" | "closure_expression" | "call_expression" => return false,
            _ => at = view.parent(outer),
        }
    }
    false
}

/// What sees the order of the local `name` bound by `holder`: every use must be a read the rule understands, and at
/// least one must show the order. A sort, a hand-over to other code or any other use silences it.
fn of_name(view: &View, holder: u32, name: &str, text: bool) -> Option<&'static str> {
    let function = outer_function(view, holder)?;
    let after = view.nodes[holder as usize].end;
    let mut sink = None;
    for read in view.below(function).filter(|node| view.kind(*node) == "identifier" && view.nodes[*node as usize].start >= after) {
        if view.text(read) != name {
            continue;
        }
        let parent = view.parent(read)?;
        let borrowed = if view.kind(parent) == "reference_expression" { parent } else { read };
        if leaves(view, borrowed) {
            if text {
                sink = Some(RETURNED);
            }
        } else if shown(view, borrowed) {
            sink = sink.or(Some(SHOWN));
        } else {
            match next_call(view, read) {
                Some((_, "join" | "concat")) => sink = sink.or(Some(JOINED)),
                Some((_, method)) if BLIND.contains(&method) => {}
                Some((call, "push" | "push_str")) if arguments(view, call).len() == 1 => {}
                _ => return None,
            }
        }
    }
    sink
}

/// Where the items of a `for` loop over a hash collection end up: written in the loop, or pushed to a local that
/// keeps their order.
pub fn of_loop(view: &View, loop_node: u32) -> Option<&'static str> {
    let body = view.field(loop_node, "body")?;
    for node in view.below(body) {
        if view.kind(node) == "macro_invocation" && view.field(node, "macro").is_some_and(|name| matches!(base(view.text(name)), "write" | "writeln" | "print" | "println")) {
            return Some(SHOWN);
        }
        if view.kind(node) != "call_expression" || !matches!(callee(view, node), Some("push" | "push_str")) {
            continue;
        }
        let Some(target) = receiver(view, node).filter(|on| view.kind(*on) == "identifier") else { continue };
        let name = view.text(target);
        let before = view.nodes[loop_node as usize].start;
        let function = outer_function(view, loop_node)?;
        let holder = view.below(function).filter(|node| {
            view.kind(*node) == "let_declaration" && view.nodes[*node as usize].end <= before && view.field(*node, "pattern").is_some_and(|pattern| view.text(pattern) == name)
        });
        if let Some(holder) = holder.last() {
            if let Some(sink) = of_name(view, holder, name, callee(view, node) == Some("push_str")) {
                return Some(sink);
            }
        }
    }
    None
}
