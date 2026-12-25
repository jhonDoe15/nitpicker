//! A filter that writes down every element it leaves out, with a function that ends when anything was written down:
//! past that point nothing was left out.
use super::leaving::enclosing_loop;
use crate::rust::rules::support::{View, arguments, callee, calls, receiver};

const FILTERS: &[&str] = &["filter_map", "flat_map"];
const GROWS: &[&str] = &["push", "extend", "insert", "append", "resize", "extend_from_slice"];
const ENDS: &[&str] = &["exit", "abort"];

/// The list that a statement before `leaf` in its block pushes to.
fn pushed_before<'f>(view: &View<'f>, leaf: u32) -> Option<&'f str> {
    let mut at = leaf;
    let block = loop {
        let outer = view.parent(at)?;
        match view.kind(outer) {
            "block" => break outer,
            "expression_statement" | "return_expression" => at = outer,
            _ => return None,
        }
    };
    let earlier = view.children(block).iter().copied().take_while(|part| *part != at);
    let pushes = earlier.filter(|part| view.kind(*part) == "expression_statement").filter_map(|part| {
        let call = view.children(part).first().copied().filter(|call| view.kind(*call) == "call_expression")?;
        receiver(view, call).filter(|_| callee(view, call) == Some("push")).map(|on| view.text(on))
    });
    pushes.last()
}

/// Every end of a callback's value: the element it keeps, or `None` after a push to the list. The ends that are neither
/// make the answer `false`.
fn ends_recorded<'f>(view: &View<'f>, value: u32, lists: &mut Vec<&'f str>) -> bool {
    match view.kind(value) {
        "block" | "else_clause" => {
            view.children(value).last().is_some_and(|last| ends_recorded(view, *last, lists))
        }
        "expression_statement" => view.children(value).first().is_some_and(|only| ends_recorded(view, *only, lists)),
        "if_expression" => {
            let branches = ["consequence", "alternative"].map(|part| view.field(value, part));
            branches.into_iter().all(|branch| branch.is_some_and(|branch| ends_recorded(view, branch, lists)))
        }
        "match_expression" => {
            let arms = view.field(value, "body").map(|body| view.children(body)).unwrap_or_default();
            let mut values = arms.iter().filter_map(|arm| view.field(*arm, "value"));
            values.all(|arm| ends_recorded(view, arm, lists))
        }
        "return_expression" => view.children(value).first().is_some_and(|given| ends_recorded(view, *given, lists)),
        "call_expression" => callee(view, value) == Some("Some"),
        _ if view.text(value) == "None" => pushed_before(view, value).map(|list| lists.push(list)).is_some(),
        _ => false,
    }
}

/// The lists that name every element a filtering callback leaves out; nothing when one is left out in silence.
fn lists_of<'f>(view: &View<'f>, filter: u32) -> Option<Vec<&'f str>> {
    let given = arguments(view, filter);
    let callback = given.first().copied().filter(|given| view.kind(*given) == "closure_expression")?;
    let body = view.field(callback, "body")?;
    let mut lists = Vec::new();
    let mut returns = view.below(body).filter(|node| view.kind(*node) == "return_expression");
    let silent = view.below(body).any(|node| view.kind(node) == "try_expression");
    let recorded = ends_recorded(view, body, &mut lists)
        && returns.all(|exit| ends_recorded(view, exit, &mut lists))
        && !silent;
    recorded.then_some(lists)
}

/// Whether a call never comes back: `exit(..)`, or a function of the file that returns `!`.
fn never_returns(view: &View, call: u32) -> bool {
    let name = callee(view, call).unwrap_or_default();
    ENDS.contains(&name)
        || view.all().filter(|node| view.kind(*node) == "function_item").any(|item| {
            view.field(item, "name").is_some_and(|other| view.text(other) == name)
                && view.field(item, "return_type").is_some_and(|written| view.text(written) == "!")
        })
}

fn leaves(view: &View, block: u32) -> bool {
    let Some(last) = view.children(block).last().copied() else { return false };
    let inner = view.children(last).first().copied().filter(|_| view.kind(last) == "expression_statement");
    let exit = inner.unwrap_or(last);
    match view.kind(exit) {
        "return_expression" => true,
        "call_expression" => never_returns(view, exit),
        "macro_invocation" => {
            let name = view.field(exit, "macro").map(|name| view.text(name)).unwrap_or_default();
            ["panic", "bail", "unreachable"].contains(&name.rsplit("::").next().unwrap_or(name))
        }
        _ => false,
    }
}

/// Whether a statement between the two bytes leaves the function when the list holds anything.
fn left_when_filled(view: &View, span: &std::ops::Range<usize>, pairing: u32, list: &str) -> bool {
    let at = view.nodes[pairing as usize].start;
    let within = |node: &u32| span.contains(&view.nodes[*node as usize].start);
    view.all().filter(within).filter(|node| view.kind(*node) == "if_expression").any(|check| {
        let tested = view.field(check, "condition").map(|condition| view.text(condition).replace(' ', ""));
        let holder = view.parent(check).filter(|outer| view.kind(*outer) == "expression_statement").unwrap_or(check);
        let around = view.parent(holder).is_some_and(|block| view.nodes[block as usize].end > at);
        let filled = [format!("!{list}.is_empty()"), format!("{list}.len()>0"), format!("{list}.len()!=0")];
        around
            && tested.is_some_and(|tested| filled.contains(&tested))
            && view.field(check, "consequence").is_some_and(|block| leaves(view, block))
    })
}

/// Whether every element that the filters of a `let` value leave out is recorded in a list, and the function leaves
/// before the pairing when such a list is filled.
pub fn left_out_ends(view: &View, value: u32, pairing: u32) -> bool {
    let filters: Vec<u32> = calls(view, value)
        .into_iter()
        .filter(|call| callee(view, *call).is_some_and(|name| FILTERS.contains(&name) || name == "filter"))
        .collect();
    let span = view.nodes[value as usize].end..view.nodes[pairing as usize].start;
    !filters.is_empty()
        && filters.into_iter().all(|filter| {
            let lists = lists_of(view, filter).filter(|lists| !lists.is_empty());
            lists.is_some_and(|lists| lists.iter().all(|list| left_when_filled(view, &span, pairing, list)))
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

/// The one statement of the function that adds to the list, as a statement of the loop's own body.
fn only_push(view: &View, function: u32, body: u32, list: &str) -> Option<u32> {
    let grows = |call: &u32| {
        callee(view, *call).is_some_and(|name| GROWS.contains(&name))
            && receiver(view, *call).is_some_and(|on| view.text(on) == list)
    };
    let mut added = calls(view, function).into_iter().filter(grows);
    let push = added.next().filter(|call| callee(view, *call) == Some("push") && added.next().is_none())?;
    view.parent(push).filter(|statement| view.children(body).contains(statement))
}

/// How a `for` over one list fills another that was empty before it; nothing when it is another kind of loop.
pub fn filled(view: &View, function: u32, walk: u32, list: &str, pairing: u32) -> Option<Filled> {
    let body = view.field(walk, "body")?;
    let push = only_push(view, function, body, list)?;
    let start = view.nodes[push as usize].start;
    let span = view.nodes[walk as usize].end..view.nodes[pairing as usize].start;
    let mut skips = view.below(body).filter(|node| {
        view.kind(*node) == "continue_expression"
            && view.nodes[*node as usize].start < start
            && enclosing_loop(view, *node) == Some(walk)
    });
    let ends = |skip: u32| pushed_before(view, skip).is_some_and(|errors| left_when_filled(view, &span, pairing, errors));
    if skips.all(ends) { Some(Filled::Each) } else { Some(Filled::Fewer) }
}
