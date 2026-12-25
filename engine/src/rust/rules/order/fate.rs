//! Where hash-ordered items end up: an iterator chain or a loop is followed to the value that keeps their order, and
//! that value to what sees it. Anything the rule cannot read ends the search without a finding, and so does a
//! returned list, which the caller may sort or read as a set: in real code most of them were.
use crate::rust::bindings::base;
use crate::rust::rules::support::{View, arguments, callee, declaration, outer_function, receiver};

/// Adapters that keep the items in the order they arrive.
const KEEPS_ORDER: &[&str] = &[
    "map",
    "filter",
    "filter_map",
    "flat_map",
    "cloned",
    "copied",
    "inspect",
    "map_while",
];
/// Types that hold items in the order they were put in.
const ORDERED: &[&str] = &["Vec", "VecDeque", "String"];
/// Macros whose text shows the order of their arguments.
const SHOWS: &[&str] = &[
    "format",
    "print",
    "println",
    "eprint",
    "eprintln",
    "write",
    "writeln",
    "assert_eq",
    "assert_ne",
];
/// Reads of a collection that do not see its order.
const BLIND: &[&str] = &["len", "is_empty", "contains", "capacity"];

const RETURNED: &str = "are returned in that order";
const SHOWN: &str = "are written or compared in that order";
const JOINED: &str = "are joined into one string in that order";

/// The method call whose receiver is `node`, with its name.
fn next_call<'f>(view: &View<'f>, node: u32) -> Option<(u32, &'f str)> {
    let field = view
        .parent(node)
        .filter(|parent| view.kind(*parent) == "field_expression")?;
    let function = view
        .parent(field)
        .filter(|parent| view.kind(*parent) == "generic_function")
        .unwrap_or(field);
    let call = view
        .parent(function)
        .filter(|call| view.kind(*call) == "call_expression")?;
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
        if !KEEPS_ORDER.contains(&name) || (name == "map" && ignores_item(view, call)) {
            return None;
        }
        at = call;
    }
}

/// Whether the closure given to `map` never reads the item, so every order gives the same output.
fn ignores_item(view: &View, call: u32) -> bool {
    let Some(closure) = arguments(view, call)
        .into_iter()
        .find(|given| view.kind(*given) == "closure_expression")
    else {
        return false;
    };
    let (Some(parameters), Some(body)) = (view.field(closure, "parameters"), view.field(closure, "body")) else {
        return false;
    };
    let named = |node: u32| view.kind(node) == "identifier";
    let names: Vec<&str> = view
        .below(parameters)
        .filter(|node| named(*node))
        .map(|node| view.text(node))
        .collect();
    let inline = |name: &str| view.text(body).contains(&format!("{{{name}"));
    !names.iter().any(|name| {
        inline(name)
            || (named(body) && view.text(body) == *name)
            || view.below(body).any(|node| named(node) && view.text(node) == *name)
    })
}

/// The type `collect` builds, from its turbofish, the `let` that takes it or the function it ends.
fn collects<'f>(view: &View<'f>, call: u32) -> Option<&'f str> {
    let written = view
        .field(call, "function")
        .filter(|function| view.kind(*function) == "generic_function");
    let turbofish = written
        .and_then(|function| view.field(function, "type_arguments"))
        .and_then(|list| view.children(list).first().copied());
    let declared = turbofish.or_else(|| {
        let holder = view.parent(call)?;
        match view.kind(holder) {
            "let_declaration" => view.field(holder, "type"),
            _ if leaves(view, call) => {
                outer_function(view, call).and_then(|function| view.field(function, "return_type"))
            }
            _ => None,
        }
    });
    declared
        .map(|ty| base(view.text(ty)))
        .filter(|built| ORDERED.contains(built))
}

fn collected(view: &View, call: u32) -> Option<&'static str> {
    if let Some((_, "join" | "concat")) = next_call(view, call) {
        return Some(JOINED);
    }
    let built = collects(view, call)?;
    let holder = view.parent(call)?;
    if view.kind(holder) == "let_declaration" {
        let pattern = view.field(holder, "pattern")?;
        return (view.kind(pattern) == "identifier")
            .then(|| of_name(view, holder, view.text(pattern), built == "String"))
            .flatten();
    }
    (built == "String" && leaves(view, call)).then_some(RETURNED)
}

/// Whether the value of `node` is what its function gives back: the tail of its body or a `return`, perhaps inside
/// `Ok(..)` or `Some(..)`.
fn leaves(view: &View, node: u32) -> bool {
    let Some(parent) = view.parent(node) else {
        return false;
    };
    match view.kind(parent) {
        "return_expression" => true,
        "block" => {
            view.children(parent).last() == Some(&node)
                && view
                    .parent(parent)
                    .is_some_and(|owner| view.kind(owner) == "function_item")
        }
        "arguments" => view
            .parent(parent)
            .is_some_and(|call| matches!(callee(view, call), Some("Ok" | "Some")) && leaves(view, call)),
        _ => false,
    }
}

/// The macro whose arguments hold `node`, by name.
fn shown(view: &View, node: u32) -> bool {
    let mut at = view.parent(node);
    while let Some(outer) = at {
        match view.kind(outer) {
            "macro_invocation" => {
                return view
                    .field(outer, "macro")
                    .is_some_and(|name| SHOWS.contains(&base(view.text(name))));
            }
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
    for read in view
        .below(function)
        .filter(|node| view.kind(*node) == "identifier" && view.nodes[*node as usize].start >= after)
    {
        if view.text(read) != name {
            continue;
        }
        let parent = view.parent(read)?;
        let borrowed = if view.kind(parent) == "reference_expression" {
            parent
        } else {
            read
        };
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

/// Whether the macro in a loop body writes to one place for every item: the standard streams, or a name from outside
/// the loop. A target made or handed out per item shows no order.
fn writes_once(view: &View, loop_node: u32, invocation: u32) -> bool {
    let Some(name) = view.field(invocation, "macro").map(|name| base(view.text(name))) else {
        return false;
    };
    if matches!(name, "print" | "println" | "eprint" | "eprintln") {
        return true;
    }
    if !matches!(name, "write" | "writeln") {
        return false;
    }
    let text = view.text(invocation);
    let target = text
        .split_once(['(', '[', '{'])
        .and_then(|(_, rest)| rest.split([',', ')']).next())
        .unwrap_or_default();
    let target = target
        .trim()
        .trim_start_matches('&')
        .trim_start_matches("mut ")
        .trim_start_matches('*');
    if target.contains("stdout") || target.contains("stderr") {
        return true;
    }
    let plain = !target.is_empty() && target.chars().all(|c| c.is_alphanumeric() || c == '_');
    plain
        && declaration(view, invocation, target)
            .is_none_or(|holder| view.nodes[holder as usize].start < view.nodes[loop_node as usize].start)
}

/// Where the items of a `for` loop over a hash collection end up: written in the loop, or pushed to a local that
/// keeps their order.
pub fn of_loop(view: &View, loop_node: u32) -> Option<&'static str> {
    let body = view.field(loop_node, "body")?;
    for node in view.below(body) {
        if view.kind(node) == "macro_invocation" && writes_once(view, loop_node, node) {
            return Some(SHOWN);
        }
        if view.kind(node) != "call_expression" || !matches!(callee(view, node), Some("push" | "push_str")) {
            continue;
        }
        let Some(target) = receiver(view, node).filter(|on| view.kind(*on) == "identifier") else {
            continue;
        };
        let name = view.text(target);
        let holder = declaration(view, loop_node, name).filter(|holder| view.kind(*holder) == "let_declaration");
        if let Some(holder) = holder {
            let string = view
                .field(holder, "value")
                .is_some_and(|value| view.text(value).starts_with("String::"));
            if let Some(sink) = of_name(view, holder, name, string || callee(view, node) == Some("push_str")) {
                return Some(sink);
            }
        }
    }
    None
}
