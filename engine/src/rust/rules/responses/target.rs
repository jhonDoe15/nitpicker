use super::origin::passes;
use crate::rust::rules::support::{View, callee};

const FAILS: &[&str] = &["unwrap", "expect"];

struct Climb {
    at: u32,
    failed: bool,
}

pub fn of(view: &View, call: u32) -> Option<u32> {
    let climb = climb(view, call)?;
    if !climb.failed && !ends(view, climb.at) {
        return None;
    }
    if let Some(named) = turbofish(view, call) {
        return Some(named);
    }
    let outer = view.parent(climb.at)?;
    if climb.failed && view.kind(outer) == "let_declaration" {
        return view.field(outer, "type");
    }
    let wrapped = view.kind(outer) == "arguments"
        && view
            .parent(outer)
            .and_then(|call| view.field(call, "function"))
            .is_some_and(|name| view.text(name) == "Ok");
    let end = if wrapped { view.parent(outer)? } else { climb.at };
    if !ends(view, end) {
        return None;
    }
    let returned = view.field(function_around(view, end)?, "return_type")?;
    if climb.failed && !wrapped {
        Some(returned)
    } else {
        first_argument(view, returned)
    }
}

fn turbofish(view: &View, call: u32) -> Option<u32> {
    let function = view
        .field(call, "function")
        .filter(|function| view.kind(*function) == "generic_function")?;
    let list = view.field(function, "type_arguments")?;
    view.children(list)
        .first()
        .copied()
        .filter(|named| view.text(*named) != "_")
}

fn climb(view: &View, call: u32) -> Option<Climb> {
    let mut climb = Climb {
        at: call,
        failed: false,
    };
    loop {
        let outer = view.parent(climb.at)?;
        match view.kind(outer) {
            "await_expression" | "parenthesized_expression" => climb.at = outer,
            "try_expression" => {
                climb = Climb {
                    at: outer,
                    failed: true,
                }
            }
            "field_expression" => {
                let Some(next) = view.parent(outer).filter(|next| passes(view, *next)) else {
                    return Some(climb);
                };
                let fails = callee(view, next).is_some_and(|name| FAILS.contains(&name));
                climb = Climb {
                    at: next,
                    failed: climb.failed || fails,
                };
            }
            _ => return Some(climb),
        }
    }
}

fn ends(view: &View, node: u32) -> bool {
    let mut at = node;
    while let Some(outer) = view.parent(at) {
        let value = match view.kind(outer) {
            "return_expression" => return true,
            "function_item" => return view.field(outer, "body") == Some(at),
            "block" => view.children(outer).last() == Some(&at),
            "expression_statement" => !view.text(outer).ends_with(';'),
            "if_expression" => view.field(outer, "condition") != Some(at),
            "match_expression" => view.field(outer, "value") != Some(at),
            "match_arm" => view.field(outer, "value") == Some(at),
            "else_clause" | "match_block" => true,
            _ => false,
        };
        if !value {
            return false;
        }
        at = outer;
    }
    false
}

fn function_around(view: &View, node: u32) -> Option<u32> {
    let mut at = view.parent(node);
    while let Some(outer) = at {
        match view.kind(outer) {
            "function_item" => return Some(outer),
            "closure_expression" | "async_block" => return None,
            _ => at = view.parent(outer),
        }
    }
    None
}

fn first_argument(view: &View, returned: u32) -> Option<u32> {
    let named = view
        .field(returned, "type")
        .filter(|named| view.text(*named).ends_with("Result"));
    let list = named.and_then(|_| view.field(returned, "type_arguments"))?;
    view.children(list).first().copied()
}
