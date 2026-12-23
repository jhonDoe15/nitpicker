//! Whether the items of an impl block are what `derive` writes for the trait.
use super::{Struct, Trait};
use crate::rust::rules::shape::{child_of_kind, only_attributes};
use crate::rust::rules::support::{View, arguments, callee, receiver};

const METHOD_PLAIN: &[&str] = &["inline", "allow", "expect", "doc"];

/// Fields compared with `==` are not safe to derive for trait objects and function pointers.
const UNDERIVABLE_EQ: &[&str] = &["dyn ", "fn("];

pub(super) fn matches(view: &View, list: u32, which: Trait, of: &Struct) -> bool {
    let items: Vec<u32> = view
        .children(list)
        .iter()
        .copied()
        .filter(|node| view.kind(*node) != "attribute_item")
        .collect();
    if which == Trait::Copy {
        return items.is_empty();
    }
    let &[method] = items.as_slice() else { return false };
    let named = |expected: &str| {
        view.field(method, "name")
            .is_some_and(|name| view.text(name) == expected)
    };
    if view.kind(method) != "function_item" || !only_attributes(view, method, METHOD_PLAIN) {
        return false;
    }
    let Some(body) = view.field(method, "body") else {
        return false;
    };
    let shadow = match which {
        Trait::Clone => "clone",
        Trait::Hash => "hash",
        _ => "",
    };
    if shadowed(view, shadow, of) {
        return false;
    }
    match which {
        Trait::Clone => named("clone") && only(view, body).is_some_and(|value| clones(view, value, of)),
        Trait::PartialEq => named("eq") && equality(view, method, body, of),
        Trait::Hash => named("hash") && hashing(view, method, body, of),
        Trait::Copy => false,
    }
}

/// Whether a field's type has a method of its own with the name, in this file: `self.f.clone()` calls that one, and
/// the derived impl calls the trait's.
fn shadowed(view: &View, method: &str, of: &Struct) -> bool {
    let base = |written: &str| {
        written
            .split('<')
            .next()
            .unwrap_or_default()
            .rsplit("::")
            .next()
            .unwrap_or_default()
            .to_string()
    };
    let inherent = view
        .all()
        .filter(|node| view.kind(*node) == "impl_item" && view.field(*node, "trait").is_none());
    let mut owners = inherent.filter(|item| {
        let items = view
            .field(*item, "body")
            .map(|list| view.children(list))
            .unwrap_or_default();
        items
            .iter()
            .any(|one| view.field(*one, "name").is_some_and(|name| view.text(name) == method))
    });
    owners.any(|item| {
        view.field(item, "type")
            .is_some_and(|owner| of.types.iter().any(|written| base(written) == base(view.text(owner))))
    })
}

/// The single expression of a block, written with or without a `;`.
fn only(view: &View, block: u32) -> Option<u32> {
    let &[one] = view.children(block) else { return None };
    match view.kind(one) {
        "expression_statement" => view.children(one).first().copied(),
        _ => Some(one),
    }
}

/// The field of `self.<name>` or `<owner>.<name>`, with or without `&`.
fn field_of(view: &View, node: u32, owner: &str) -> Option<String> {
    let node = if view.kind(node) == "reference_expression" {
        *view.children(node).last()?
    } else {
        node
    };
    if view.kind(node) != "field_expression" || view.text(view.field(node, "value")?) != owner {
        return None;
    }
    Some(view.text(view.field(node, "field")?).to_string())
}

/// Whether a value copies the field: `self.f`, `self.f.clone()` or `Clone::clone(&self.f)`.
fn copies(view: &View, value: u32, field: &str) -> bool {
    let is_field = |node: u32| field_of(view, node, "self").as_deref() == Some(field);
    if view.kind(value) != "call_expression" {
        return view.kind(value) == "field_expression" && is_field(value);
    }
    if callee(view, value) != Some("clone") {
        return false;
    }
    match (receiver(view, value), arguments(view, value).as_slice()) {
        (Some(on), []) => is_field(on),
        (None, &[given]) => {
            view.field(value, "function")
                .is_some_and(|path| view.text(path) == "Clone::clone")
                && is_field(given)
        }
        _ => false,
    }
}

fn clones(view: &View, value: u32, of: &Struct) -> bool {
    let named = |node: u32| matches!(view.text(node), "Self") || view.text(node) == of.name;
    match view.kind(value) {
        "struct_expression" if !of.tuple => {
            let Some(list) = view.field(value, "body") else {
                return false;
            };
            let mut given: Vec<&str> = Vec::new();
            let all = view.children(list).iter().copied().all(|part| {
                let Some(name) = view.field(part, "field").map(|name| view.text(name)) else {
                    return false;
                };
                given.push(name);
                view.field(part, "value").is_some_and(|value| copies(view, value, name))
            });
            view.field(value, "name").is_some_and(named) && all && same_fields(&given, of)
        }
        "call_expression" if of.tuple => {
            let given = arguments(view, value);
            view.field(value, "function").is_some_and(named)
                && given.len() == of.fields.len()
                && given
                    .iter()
                    .zip(&of.fields)
                    .all(|(argument, field)| copies(view, *argument, field))
        }
        "identifier" | "self" => of.fields.is_empty() && named(value),
        _ => false,
    }
}

/// Whether the names are each field of the struct exactly once.
fn same_fields(names: &[&str], of: &Struct) -> bool {
    let mut names: Vec<&str> = names.to_vec();
    let mut fields: Vec<&str> = of.fields.iter().map(String::as_str).collect();
    names.sort_unstable();
    fields.sort_unstable();
    names == fields
}

/// The name of the parameter after `self`.
fn other_name<'f>(view: &View<'f>, method: u32) -> Option<&'f str> {
    let parameters = view.field(method, "parameters")?;
    child_of_kind(view, parameters, "self_parameter")?;
    let parameter = child_of_kind(view, parameters, "parameter")?;
    view.field(parameter, "pattern").map(|name| view.text(name))
}

/// The operands of a chain of `&&`.
fn conjuncts(view: &View, node: u32, out: &mut Vec<u32>) {
    if view.kind(node) == "binary_expression" && view.marks(node) == "&&" {
        for side in view.children(node).to_vec() {
            conjuncts(view, side, out);
        }
    } else {
        out.push(node);
    }
}

fn equality(view: &View, method: u32, body: u32, of: &Struct) -> bool {
    let underivable = of
        .types
        .iter()
        .any(|written| UNDERIVABLE_EQ.iter().any(|part| written.contains(part)));
    let (Some(other), Some(value), false) = (other_name(view, method), only(view, body), underivable) else {
        return false;
    };
    if of.fields.is_empty() {
        return view.text(value) == "true";
    }
    let mut parts = Vec::new();
    conjuncts(view, value, &mut parts);
    let compared: Vec<Option<String>> = parts
        .into_iter()
        .map(|part| {
            let &[left, right] = view.children(part) else {
                return None;
            };
            let equals = view.kind(part) == "binary_expression" && view.marks(part) == "==";
            let read =
                |node: u32, owner: &str| field_of(view, node, owner).filter(|_| view.kind(node) == "field_expression");
            let pair = |one: u32, two: u32| read(one, "self").filter(|field| read(two, other).as_ref() == Some(field));
            pair(left, right).or_else(|| pair(right, left)).filter(|_| equals)
        })
        .collect();
    let names: Vec<&str> = compared.iter().flatten().map(String::as_str).collect();
    names.len() == compared.len() && names.iter().copied().eq(of.fields.iter().map(String::as_str))
}

/// The field one statement feeds into the hasher: `self.f.hash(state)` or `Hash::hash(&self.f, state)`.
fn hashed(view: &View, call: u32, state: &str) -> Option<String> {
    if view.kind(call) != "call_expression" || callee(view, call) != Some("hash") {
        return None;
    }
    let is_state = |node: u32| view.text(node) == state;
    match (receiver(view, call), arguments(view, call).as_slice()) {
        (Some(on), &[into]) if is_state(into) => field_of(view, on, "self"),
        (None, &[on, into])
            if is_state(into)
                && view
                    .field(call, "function")
                    .is_some_and(|path| view.text(path) == "Hash::hash") =>
        {
            field_of(view, on, "self")
        }
        _ => None,
    }
}

fn hashing(view: &View, method: u32, body: u32, of: &Struct) -> bool {
    let Some(state) = other_name(view, method) else {
        return false;
    };
    let fed: Vec<Option<String>> = view
        .children(body)
        .iter()
        .copied()
        .map(|statement| {
            let call = if view.kind(statement) == "expression_statement" {
                view.children(statement).first().copied()?
            } else {
                statement
            };
            hashed(view, call, state)
        })
        .collect();
    fed.len() == of.fields.len()
        && fed
            .iter()
            .zip(&of.fields)
            .all(|(found, field)| found.as_ref() == Some(field))
}
