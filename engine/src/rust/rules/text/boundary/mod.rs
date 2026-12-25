mod anchors;
mod callers;
mod guard;
mod lengths;
#[cfg(test)]
mod tests;

pub use anchors::{anchor, of_name};
pub use callers::{Sites, passed};
pub use guard::guarded;
pub use lengths::{is_line_start, leads_back, leads_on, moves_on, starts_with};

use crate::rust::rules::support::{View, arguments, callee, declaration, outer_function, receiver};
use anchors::ascii;

fn names(view: &View, pattern: u32) -> Vec<u32> {
    view.below(pattern)
        .filter(|inner| view.kind(*inner) == "identifier")
        .collect()
}

fn closure_of(view: &View, call: u32) -> Option<(u32, u32)> {
    let closure = arguments(view, call)
        .into_iter()
        .rfind(|argument| view.kind(*argument) == "closure_expression")?;
    Some((view.field(closure, "parameters")?, view.field(closure, "body")?))
}

/// Whether the node is the length of `base`, or a variable that holds it.
pub fn is_length(view: &View, node: u32, base: &str) -> bool {
    let value = match view.kind(node) {
        "identifier" => bound_value(view, node, view.text(node)),
        _ => Some(node),
    };
    value.is_some_and(|value| {
        let measures = view.kind(value) == "call_expression" && callee(view, value) == Some("len");
        measures && receiver(view, value).is_some_and(|on| is_base(view, on, base) || is_bytes_of(view, on, base))
    })
}

/// Whether a value is the string `base` or the start of it: `&base[..at]`, or a choice between the two.
fn starts_base(view: &View, value: u32, base: &str) -> bool {
    let text = view.text(value).trim_start_matches('&');
    let part = text
        .strip_prefix(base)
        .is_some_and(|rest| rest.starts_with("[..") || rest == ".as_str()");
    let chosen = || {
        let either = arguments(view, value);
        let cut = closure_of(view, value);
        callee(view, value) == Some("map_or")
            && either.first().is_some_and(|other| starts_base(view, *other, base))
            && cut.is_some_and(|(_, cut)| starts_base(view, cut, base))
    };
    text == base || part || (view.kind(value) == "call_expression" && chosen())
}

fn is_base(view: &View, searched: u32, base: &str) -> bool {
    let named = || {
        let text = view.text(searched);
        bound_value(view, searched, text)
            .is_some_and(|value| !reassigned(view, searched, text) && starts_base(view, value, base))
    };
    starts_base(view, searched, base) || (view.kind(searched) == "identifier" && named())
}

fn visible(view: &View, holder: u32, used: u32) -> bool {
    view.kind(holder) != "let_declaration"
        || view
            .parent(holder)
            .is_some_and(|block| view.below(block).contains(&used))
}

/// The assignments to a variable in the function around `used`.
pub fn assignments(view: &View, used: u32, name: &str) -> Vec<u32> {
    let Some(function) = outer_function(view, used) else {
        return Vec::new();
    };
    let writes = |node: &u32| matches!(view.kind(*node), "assignment_expression" | "compound_assignment_expr");
    let all = view.below(function).filter(writes);
    all.filter(|node| view.field(*node, "left").is_some_and(|left| view.text(left) == name))
        .collect()
}

pub fn assigned(view: &View, scope: u32, name: &str, before: usize) -> bool {
    view.below(scope).any(|node| {
        let writes = matches!(view.kind(node), "assignment_expression" | "compound_assignment_expr");
        let target = writes.then(|| view.field(node, "left")).flatten();
        view.nodes[node as usize].end <= before && target.is_some_and(|left| view.text(left) == name)
    })
}

fn reassigned(view: &View, used: u32, name: &str) -> bool {
    outer_function(view, used).is_some_and(|function| assigned(view, function, name, usize::MAX))
}

pub fn bound_value(view: &View, used: u32, name: &str) -> Option<u32> {
    let holder = declaration(view, used, name).filter(|holder| visible(view, *holder, used))?;
    let (pattern, value) = (view.field(holder, "pattern")?, view.field(holder, "value")?);
    if view.kind(pattern) != "tuple_pattern" || view.kind(value) != "tuple_expression" {
        return Some(value);
    }
    let at = view
        .children(pattern)
        .iter()
        .position(|part| view.text(*part).trim_start_matches("mut ") == name)?;
    view.children(value).get(at).copied()
}

fn is_bytes_of(view: &View, node: u32, base: &str) -> bool {
    let value = match view.kind(node) {
        "identifier" => bound_value(view, node, view.text(node)),
        _ => Some(node),
    };
    value.is_some_and(|value| {
        let converts = view.kind(value) == "call_expression" && callee(view, value) == Some("as_bytes");
        converts && receiver(view, value).is_some_and(|on| is_base(view, on, base))
    })
}

pub fn width(view: &View, offset: u32, base: &str) -> Option<usize> {
    match view.kind(offset) {
        "identifier" => of_name(view, offset, base),
        _ => anchor(view, offset, base),
    }
}

pub fn offset_within(view: &View, from: u32, offset: u32, base: &str) -> bool {
    let rest = format!("{base}[{}..]", view.text(from));
    view.kind(offset) == "identifier" && of_name(view, offset, &rest).is_some()
}
