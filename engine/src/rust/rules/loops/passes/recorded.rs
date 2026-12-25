//! A filter that writes down every element it leaves out, with a function that ends when anything was written down:
//! past that point nothing was left out.
use super::leaving::{leaves, loop_of};
use crate::rust::rules::loops::known::{FALSE, Fact, TRUE, facts_at};
use crate::rust::rules::loops::pairing::DROPS;
use crate::rust::rules::support::{View, arguments, callee, calls, declaration, receiver};

const FILTERS: &[&str] = &["filter_map", "flat_map"];
const SHRINKS: &[&str] = &["pop", "drain", "split_off", "clear"];
const GROWS: &[&str] = &[
    "push",
    "extend",
    "insert",
    "append",
    "resize",
    "resize_with",
    "extend_from_slice",
    "fill",
];

/// The statements before `leaf` in its block.
fn statements_before(view: &View, leaf: u32) -> Vec<u32> {
    let mut at = leaf;
    while let Some(outer) = view.parent(at) {
        match view.kind(outer) {
            "block" => {
                return view
                    .children(outer)
                    .iter()
                    .copied()
                    .take_while(|part| *part != at)
                    .collect();
            }
            "expression_statement" | "return_expression" => at = outer,
            _ => break,
        }
    }
    Vec::new()
}

/// The expression of a statement.
fn expression(view: &View, statement: u32) -> u32 {
    let inner = view
        .children(statement)
        .first()
        .filter(|_| view.kind(statement) == "expression_statement");
    inner.copied().unwrap_or(statement)
}

fn pushed_to<'f>(view: &View<'f>, statement: u32) -> Option<&'f str> {
    let call = Some(expression(view, statement)).filter(|call| view.kind(*call) == "call_expression")?;
    receiver(view, call)
        .filter(|_| callee(view, call) == Some("push"))
        .map(|on| view.text(on))
}

/// The list that a statement before `leaf` in its block pushes to.
fn pushed_before<'f>(view: &View<'f>, leaf: u32) -> Option<&'f str> {
    statements_before(view, leaf)
        .into_iter()
        .filter_map(|statement| pushed_to(view, statement))
        .last()
}

/// Every end of a callback's value: the element it keeps, or `None` after a push to the list. The ends that are neither
/// make the answer `false`.
fn ends_recorded<'f>(view: &View<'f>, value: u32, lists: &mut Vec<&'f str>) -> bool {
    match view.kind(value) {
        "block" | "else_clause" => view
            .children(value)
            .last()
            .is_some_and(|last| ends_recorded(view, *last, lists)),
        "expression_statement" => view
            .children(value)
            .first()
            .is_some_and(|only| ends_recorded(view, *only, lists)),
        "if_expression" => {
            let branches = ["consequence", "alternative"].map(|part| view.field(value, part));
            branches
                .into_iter()
                .all(|branch| branch.is_some_and(|branch| ends_recorded(view, branch, lists)))
        }
        "match_expression" => {
            let arms = view
                .field(value, "body")
                .map(|body| view.children(body))
                .unwrap_or_default();
            let mut values = arms.iter().filter_map(|arm| view.field(*arm, "value"));
            values.all(|arm| ends_recorded(view, arm, lists))
        }
        "return_expression" => view
            .children(value)
            .first()
            .is_some_and(|given| ends_recorded(view, *given, lists)),
        "call_expression" => callee(view, value) == Some("Some"),
        _ if view.text(value) == "None" => pushed_before(view, value).map(|list| lists.push(list)).is_some(),
        _ => false,
    }
}

/// The lists that name every element a filtering callback leaves out; nothing when one is left out in silence.
fn lists_of<'f>(view: &View<'f>, filter: u32) -> Option<Vec<&'f str>> {
    let given = arguments(view, filter);
    let callback = given
        .first()
        .copied()
        .filter(|given| view.kind(*given) == "closure_expression")?;
    let body = view.field(callback, "body")?;
    let mut lists = Vec::new();
    let mut returns = view.below(body).filter(|node| view.kind(*node) == "return_expression");
    let silent = view.below(body).any(|node| view.kind(node) == "try_expression");
    let recorded =
        ends_recorded(view, body, &mut lists) && returns.all(|exit| ends_recorded(view, exit, &mut lists)) && !silent;
    recorded.then_some(lists)
}

/// Whether a check between the byte and the pairing says that the list is empty, and it only grew before that check.
fn known_empty(view: &View, from: usize, pairing: u32, list: &str) -> bool {
    let tested = [format!("{list}.is_empty()"), format!("{list}.len()")];
    let empty = |fact: &Fact| match (fact.operator, fact.right.as_str()) {
        (TRUE, "") => fact.left == tested[0],
        ("==" | "<=", "0") | ("<", "1") => fact.left == tested[1],
        _ => false,
    };
    let shrinks = |before: usize| {
        view.all()
            .filter(|node| view.nodes[*node as usize].start < before)
            .any(|node| match view.kind(node) {
                "call_expression" => {
                    let drops = callee(view, node).is_some_and(|name| DROPS.contains(&name) || SHRINKS.contains(&name));
                    drops
                        && receiver(view, node).is_some_and(|on| view.text(on) == list)
                        && same_function(view, node, pairing)
                }
                "assignment_expression" => {
                    view.field(node, "left").is_some_and(|left| view.text(left) == list)
                        && same_function(view, node, pairing)
                }
                _ => false,
            })
    };
    facts_at(view, pairing)
        .iter()
        .any(|fact| fact.since >= from && empty(fact) && !shrinks(fact.since))
}

fn function_of(view: &View, node: u32) -> Option<u32> {
    std::iter::successors(Some(node), |at| view.parent(*at)).find(|at| view.kind(*at) == "function_item")
}

fn same_function(view: &View, one: u32, other: u32) -> bool {
    function_of(view, one) == function_of(view, other)
}

/// Whether an assignment raises a flag that nothing sets back, and a check after the byte says it was not raised.
fn known_unraised(view: &View, from: usize, pairing: u32, assignment: u32) -> bool {
    let Some((flag, raised)) = view.field(assignment, "left").zip(view.field(assignment, "right")) else {
        return false;
    };
    let (flag, raised) = (view.text(flag), view.text(raised));
    let start = match raised {
        TRUE => FALSE,
        FALSE => TRUE,
        _ => return false,
    };
    let declared = declaration(view, assignment, flag).and_then(|holder| view.field(holder, "value"));
    let kept = view
        .all()
        .filter(|node| view.kind(*node) == "assignment_expression" && same_function(view, *node, pairing))
        .all(|node| {
            let sets = view.field(node, "left").is_some_and(|left| view.text(left) == flag);
            !sets
                || view
                    .field(node, "right")
                    .is_some_and(|value| view.text(value) == raised)
        });
    let clear =
        |fact: &Fact| fact.left == flag && (fact.operator == start || fact.operator == "==" && fact.right == start);
    kept && declared.is_some_and(|value| view.text(value) == start)
        && facts_at(view, pairing)
            .iter()
            .any(|fact| fact.since >= from && clear(fact))
}

/// Whether a statement writes down what a pass leaves out, in a list or a flag that is known to be clear at the pairing.
fn records(view: &View, from: usize, pairing: u32, statement: u32) -> bool {
    match view.kind(statement) {
        "block" | "else_clause" => view
            .children(statement)
            .iter()
            .any(|part| records(view, from, pairing, *part)),
        _ => {
            let inner = expression(view, statement);
            let raised = view.kind(inner) == "assignment_expression" && known_unraised(view, from, pairing, inner);
            raised || pushed_to(view, statement).is_some_and(|errors| known_empty(view, from, pairing, errors))
        }
    }
}

/// Whether a branch ends the function, or the loop it is in, without starting the next pass of `walk`.
fn ends_walk(view: &View, branch: u32, walk: u32) -> bool {
    let block = if view.kind(branch) == "else_clause" {
        view.children(branch).last().copied().unwrap_or(branch)
    } else {
        branch
    };
    let last = if view.kind(block) == "block" {
        view.children(block).last().copied()
    } else {
        Some(block)
    };
    let last = last.map(|last| expression(view, last));
    let moves_on = last
        .filter(|last| view.kind(*last) == "continue_expression")
        .and_then(|exit| loop_of(view, exit));
    leaves(view, branch).is_some() || moves_on.is_some_and(|pass| pass != walk)
}

/// Whether every element that the filters of a `let` value leave out is recorded in a list, and the function leaves
/// before the pairing when such a list is filled.
pub fn left_out_ends(view: &View, value: u32, pairing: u32) -> bool {
    let filters: Vec<u32> = calls(view, value)
        .into_iter()
        .filter(|call| callee(view, *call).is_some_and(|name| FILTERS.contains(&name) || name == "filter"))
        .collect();
    let from = view.nodes[value as usize].end;
    !filters.is_empty()
        && filters.into_iter().all(|filter| {
            let lists = lists_of(view, filter).filter(|lists| !lists.is_empty());
            lists.is_some_and(|lists| lists.iter().all(|list| known_empty(view, from, pairing, list)))
        })
}

/// How the entries of a list that a loop fills stand to the entries it walks.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filled {
    /// One entry for each, or the function has ended.
    Each,
    /// A pass can go on without adding one, and nothing says so.
    Fewer,
}

/// The one call of the function that adds to the list.
fn only_push(view: &View, function: u32, list: &str) -> Option<u32> {
    let grows = |call: &u32| {
        callee(view, *call).is_some_and(|name| GROWS.contains(&name))
            && receiver(view, *call).is_some_and(|on| view.text(on) == list)
    };
    let mut added = calls(view, function).into_iter().filter(grows);
    added
        .next()
        .filter(|call| callee(view, *call) == Some("push") && added.next().is_none())
}

/// The branches that run instead of the push, up to the loop's body, with `None` for an `else` that is not there.
/// Nothing when the push is in more than branches, as in a loop or a closure of its own.
fn instead_of(view: &View, push: u32, body: u32) -> Option<Vec<Option<u32>>> {
    let mut branches = Vec::new();
    let mut at = push;
    while at != body {
        let outer = view.parent(at)?;
        match view.kind(outer) {
            "if_expression" => {
                let other = if view.field(outer, "consequence") == Some(at) {
                    "alternative"
                } else {
                    "consequence"
                };
                branches.push(view.field(outer, other));
            }
            "match_block" => {
                let arms = view
                    .children(outer)
                    .iter()
                    .filter(|arm| **arm != at && view.kind(**arm) == "match_arm");
                branches.extend(arms.map(|arm| view.field(*arm, "value")));
            }
            "block" | "expression_statement" | "else_clause" | "match_arm" | "match_expression" => {}
            _ => return None,
        }
        at = outer;
    }
    Some(branches)
}

/// How a `for` over one list fills another that was empty before it; nothing when it is another kind of loop.
pub fn filled(view: &View, function: u32, walk: u32, list: &str, pairing: u32) -> Option<Filled> {
    let body = view.field(walk, "body")?;
    let push = only_push(view, function, list)?;
    let branches = instead_of(view, push, body)?;
    let rearranges = |call: u32| {
        callee(view, call).is_some_and(|name| DROPS.contains(&name) || name.starts_with("sort") || name == "reverse")
            && receiver(view, call).is_some_and(|on| view.text(on) == list)
    };
    let starts_empty = declaration(view, push, list)
        .and_then(|holder| view.field(holder, "value"))
        .is_some_and(|made| {
            let made = view.text(made);
            made == "vec![]"
                || made.ends_with("new()")
                || made.ends_with("default()")
                || made.contains("with_capacity(")
        });
    if !starts_empty || calls(view, function).into_iter().any(rearranges) {
        return None;
    }
    let start = view.nodes[push as usize].start;
    let from = view.nodes[walk as usize].end;
    let mut skips = view.below(body).filter(|node| {
        view.kind(*node) == "continue_expression"
            && view.nodes[*node as usize].start < start
            && loop_of(view, *node) == Some(walk)
    });
    let ends = |skip: u32| {
        statements_before(view, skip)
            .into_iter()
            .any(|statement| records(view, from, pairing, statement))
    };
    let kept = |branch: u32| ends_walk(view, branch, walk) || records(view, from, pairing, branch);
    let each = skips.all(ends) && branches.into_iter().all(|branch| branch.is_some_and(kept));
    Some(if each { Filled::Each } else { Filled::Fewer })
}
