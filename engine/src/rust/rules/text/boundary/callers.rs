//! What the calls of a private function pass as an offset into a string that they pass too.
use crate::rust::rules::support::{View, arguments, bound, callee, declaration, in_test, outer_function};
use std::collections::HashMap;

/// An offset that a call passes, with the text of the string it is passed for.
pub struct Passed<'f> {
    pub call: u32,
    pub offset: u32,
    pub base: &'f str,
}

/// Where a parameter stands: its place in the list, and its place in a tuple pattern.
type Slot = (usize, Option<usize>);

fn parameters(view: &View, function: u32) -> Vec<u32> {
    let list = view
        .field(function, "parameters")
        .map(|list| view.children(list))
        .unwrap_or_default();
    list.iter()
        .copied()
        .filter(|parameter| view.kind(*parameter) == "parameter")
        .collect()
}

fn slot(view: &View, function: u32, used: u32, name: &str) -> Option<Slot> {
    let holder = declaration(view, used, name).filter(|holder| view.kind(*holder) == "parameter")?;
    let at = parameters(view, function)
        .iter()
        .position(|parameter| *parameter == holder)?;
    let pattern = view.field(holder, "pattern")?;
    if view.kind(pattern) != "tuple_pattern" {
        return Some((at, None));
    }
    let names = |part: u32| bound(view, part).iter().any(|inner| inner == name);
    Some((at, Some(view.children(pattern).iter().position(|part| names(*part))?)))
}

/// Whether a node is a module in another file, whose code can call private functions here.
fn is_child_file(view: &View, node: u32) -> bool {
    view.kind(node) == "mod_item" && view.field(node, "body").is_none() && !in_test(view, node)
}

/// Where the file calls each function and how often it names it, read once.
pub struct Sites<'f> {
    calls: HashMap<&'f str, Vec<u32>>,
    named: HashMap<&'f str, usize>,
    has_child_files: bool,
}

impl<'f> Sites<'f> {
    pub fn of(view: &View<'f>) -> Sites<'f> {
        let mut sites = Sites {
            calls: HashMap::new(),
            named: HashMap::new(),
            has_child_files: false,
        };
        for node in view.all() {
            match view.kind(node) {
                "call_expression" => {
                    if let Some(name) = callee(view, node) {
                        sites.calls.entry(name).or_default().push(node);
                    }
                }
                "identifier" | "field_identifier" => *sites.named.entry(view.text(node)).or_default() += 1,
                _ => sites.has_child_files |= is_child_file(view, node),
            }
        }
        sites
    }
}

/// Whether only the file itself can call the function: it has no `pub`, and no trait declares it.
fn is_private(view: &View, function: u32) -> bool {
    let shown = view
        .children(function)
        .iter()
        .any(|part| view.kind(*part) == "visibility_modifier");
    let holder = view.parent(function).and_then(|list| view.parent(list));
    let of_trait = holder.is_some_and(|holder| {
        view.kind(holder) == "trait_item" || (view.kind(holder) == "impl_item" && view.field(holder, "trait").is_some())
    });
    !shown && !of_trait
}

fn argument(view: &View, call: u32, (at, part): Slot, count: usize) -> Option<u32> {
    let given = arguments(view, call);
    let receiver = given.len().checked_sub(count)?;
    let argument = *given.get(at + receiver)?;
    match part {
        Some(part) if view.kind(argument) == "tuple_expression" => view.children(argument).get(part).copied(),
        _ => Some(argument),
    }
}

/// What every call passes for the parameter `name` that `used` reads, when `base` is a parameter too and no code
/// outside the file can call the function. Nothing when the function is also handed on as a value or never called.
pub fn passed<'f>(view: &View<'f>, sites: &Sites, used: u32, name: &str, base: &str) -> Option<Vec<Passed<'f>>> {
    let function =
        outer_function(view, used).filter(|function| !sites.has_child_files && is_private(view, *function))?;
    let called = view.text(view.field(function, "name")?);
    let (offset, string) = (slot(view, function, used, name)?, slot(view, function, used, base)?);
    let calls = sites.calls.get(called)?;
    if sites.named.get(called) != Some(&(calls.len() + 1)) {
        return None;
    }
    let count = parameters(view, function).len();
    let outside: Vec<u32> = calls.iter().copied().filter(|call| !in_test(view, *call)).collect();
    let found: Option<Vec<Passed>> = outside
        .into_iter()
        .map(|call| {
            let string = argument(view, call, string, count)?;
            let base = view.text(string).trim_start_matches('&');
            Some(Passed {
                call,
                offset: argument(view, call, offset, count)?,
                base,
            })
        })
        .collect();
    found.filter(|found| !found.is_empty())
}
