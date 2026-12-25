//! What the calls of a private function pass as an offset into a string that they pass too.
use crate::rust::rules::support::{View, arguments, bound, callee, calls, declaration, in_test, outer_function};

/// An offset that a call passes, with the text of the string it is passed for.
pub struct Passed<'f> {
    pub call: u32,
    pub offset: u32,
    pub base: &'f str,
}

/// Where a parameter stands: its place in the list, and its place in a tuple pattern.
type Slot = (usize, Option<usize>);

fn parameters(view: &View, function: u32) -> Vec<u32> {
    let list = view.field(function, "parameters").map(|list| view.children(list)).unwrap_or_default();
    list.iter().copied().filter(|parameter| view.kind(*parameter) == "parameter").collect()
}

fn slot(view: &View, function: u32, used: u32, name: &str) -> Option<Slot> {
    let holder = declaration(view, used, name).filter(|holder| view.kind(*holder) == "parameter")?;
    let at = parameters(view, function).iter().position(|parameter| *parameter == holder)?;
    let pattern = view.field(holder, "pattern")?;
    if view.kind(pattern) != "tuple_pattern" {
        return Some((at, None));
    }
    let names = |part: u32| bound(view, part).iter().any(|inner| inner == name);
    Some((at, Some(view.children(pattern).iter().position(|part| names(*part))?)))
}

/// Whether the file has a module in another file, whose code can call private functions here.
fn has_child_files(view: &View) -> bool {
    let mut modules = view.all().filter(|node| view.kind(*node) == "mod_item" && view.field(*node, "body").is_none());
    modules.any(|module| !in_test(view, module))
}

/// Whether only the file itself can call the function: it has no `pub`, no trait declares it, and the file has no
/// modules in other files.
fn is_private(view: &View, function: u32) -> bool {
    let shown = view.children(function).iter().any(|part| view.kind(*part) == "visibility_modifier");
    let holder = view.parent(function).and_then(|list| view.parent(list));
    let of_trait = holder.is_some_and(|holder| {
        view.kind(holder) == "trait_item" || (view.kind(holder) == "impl_item" && view.field(holder, "trait").is_some())
    });
    !shown && !of_trait && !has_child_files(view)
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
pub fn passed<'f>(view: &View<'f>, used: u32, name: &str, base: &str) -> Option<Vec<Passed<'f>>> {
    let function = outer_function(view, used).filter(|function| is_private(view, *function))?;
    let called = view.text(view.field(function, "name")?);
    let (offset, string) = (slot(view, function, used, name)?, slot(view, function, used, base)?);
    let sites: Vec<u32> = calls(view, 0).into_iter().filter(|call| callee(view, *call) == Some(called)).collect();
    let is_name = |node: &u32| matches!(view.kind(*node), "identifier" | "field_identifier") && view.text(*node) == called;
    if view.all().filter(is_name).count() != sites.len() + 1 {
        return None;
    }
    let count = parameters(view, function).len();
    let outside: Vec<u32> = sites.into_iter().filter(|call| !in_test(view, *call)).collect();
    let found: Option<Vec<Passed>> = outside
        .into_iter()
        .map(|call| {
            let string = argument(view, call, string, count)?;
            let base = view.text(string).trim_start_matches('&');
            Some(Passed { call, offset: argument(view, call, offset, count)?, base })
        })
        .collect();
    found.filter(|found| !found.is_empty())
}
