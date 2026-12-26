//! NullAway's contract handler at a call: `@Contract` clauses ending in `fail` throw after the call in the flow
//! graph, and a clause that one argument being null decides fixes that argument on the paths where it cannot be.
use super::{NONNULL, NULL};
use crate::java::flow::cfg::{Guard, unwrap};
use crate::java::types::expr::Call;
use tree_sitter::Node;

/// `String.split` as Java has it: trailing empty parts are dropped.
fn java_split<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    let mut parts: Vec<&str> = text.split(separator).collect();
    while parts.last().is_some_and(|part| part.is_empty()) {
        parts.pop();
    }
    parts
}

/// The clauses of the called method's contract that name one value per parameter, as antecedent and consequent.
fn clauses(call: &Call) -> Vec<(Vec<&str>, &str)> {
    let contract = call.method.contract.trim();
    if contract.is_empty() {
        return Vec::new();
    }
    java_split(contract, ";")
        .into_iter()
        .filter_map(|clause| {
            let parts = java_split(clause, "->");
            let [given, result] = parts.as_slice() else { return None };
            let given: Vec<&str> = if given.trim().is_empty() {
                Vec::new()
            } else {
                java_split(given, ",").into_iter().map(str::trim).collect()
            };
            (given.len() == call.method.parameters.len()).then_some((given, result.trim()))
        })
        .collect()
}

/// Whether the last parameter of a variable arity call gets an array made of the written arguments.
pub(super) fn packed(call: &Call, written: usize, whole: impl Fn() -> bool) -> bool {
    call.method.varargs && !(written == call.method.parameters.len() && whole())
}

/// What the flow graph adds after the call for each clause ending in `fail`: one `true` or `false` value decides
/// it, the others being `_`, or it always fails. Positions count the written arguments.
pub(super) fn guards(call: &Call, written: usize, whole: impl Fn() -> bool) -> Vec<Guard> {
    let last = call.method.parameters.len().wrapping_sub(1);
    let packed = packed(call, written, whole);
    clauses(call)
        .into_iter()
        .filter(|(_, result)| *result == "fail")
        .filter_map(|(given, _)| {
            let mut decided = None;
            for (at, part) in given.iter().enumerate() {
                match *part {
                    "_" => {}
                    "true" | "false" if decided.is_none() => decided = Some((at, *part == "true")),
                    _ => return None,
                }
            }
            match decided {
                None => Some(Guard::Always),
                Some((at, _)) if packed && at == last => None,
                Some((at, true)) => Some(Guard::When(at)),
                Some((at, false)) => Some(Guard::Unless(at)),
            }
        })
        .collect()
}

/// Where an argument known by one clause becomes non-null: when the call returns true, false, or at all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Side {
    Then,
    Else,
    Both,
}

/// The arguments the clauses fix to non-null and on which side, as NullAway's contract handler finds them from the
/// values the arguments had: each clause must leave exactly one argument undecided, and that one being null
/// must imply the consequent.
pub(super) fn updates<'t>(
    call: &Call,
    arguments: &[Node<'t>],
    whole: impl Fn() -> bool,
    constant: impl Fn(Node<'t>) -> Option<bool>,
    value: impl Fn(Node<'t>) -> u8,
) -> Vec<(Node<'t>, Side)> {
    let last = call.method.parameters.len().wrapping_sub(1);
    let packed = packed(call, arguments.len(), whole);
    let argument = |at: usize| {
        if packed && at == last {
            None
        } else {
            arguments.get(at).copied()
        }
    };
    let state = |(at, part): (usize, &&str)| match *part {
        "_" => Part::Holds,
        "true" | "false" => {
            let wanted = *part == "true";
            let Some(written) = argument(at) else {
                return Part::Fails;
            };
            if let Some(given) = constant(written) {
                return if given == wanted { Part::Holds } else { Part::Fails };
            }
            match null_test(written, &value) {
                Some((target, is_null)) => {
                    let nullness = if is_null == wanted { NULL } else { NONNULL };
                    if value(target) == nullness {
                        Part::Holds
                    } else {
                        Part::Open(Some(target), nullness)
                    }
                }
                None => Part::Fails,
            }
        }
        "!null" if argument(at).is_none_or(|written| value(written) == NONNULL) => Part::Holds,
        "!null" => Part::Open(argument(at), NONNULL),
        "null" => Part::Open(argument(at), NULL),
        _ => Part::Fails,
    };
    let mut found = Vec::new();
    for (given, result) in clauses(call) {
        let Some((Some(target), NULL)) = only_open(given.iter().enumerate().map(state)) else {
            continue;
        };
        let side = match result {
            "false" => Side::Then,
            "true" => Side::Else,
            "fail" => Side::Both,
            _ => continue,
        };
        found.push((target, side));
    }
    found
}

/// What is known about one part of a clause: an open one holds when the argument has the value beside it.
enum Part<'t> {
    Holds,
    Fails,
    Open(Option<Node<'t>>, u8),
}

/// The one open part of a clause whose other parts all hold.
fn only_open<'t>(parts: impl Iterator<Item = Part<'t>>) -> Option<(Option<Node<'t>>, u8)> {
    let mut open = None;
    for part in parts {
        match part {
            Part::Holds => {}
            Part::Open(argument, nullness) if open.is_none() => open = Some((argument, nullness)),
            Part::Open(..) | Part::Fails => return None,
        }
    }
    open
}

/// The compared side of `a == b` or `a != b` where the other side is null, and whether the test is `==`.
fn null_test<'t>(written: Node<'t>, value: &impl Fn(Node<'t>) -> u8) -> Option<(Node<'t>, bool)> {
    let test = unwrap(written);
    if test.kind() != "binary_expression" {
        return None;
    }
    let is_null = match test.child_by_field_name("operator")?.kind() {
        "==" => true,
        "!=" => false,
        _ => return None,
    };
    let (left, right) = (test.child_by_field_name("left")?, test.child_by_field_name("right")?);
    if value(left) == NULL {
        Some((right, is_null))
    } else if value(right) == NULL {
        Some((left, is_null))
    } else {
        None
    }
}
