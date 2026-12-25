//! The conditions on the key of a sort: a closure over one item, without effects, that builds a value on the heap.
use super::effects::{is_pure, macro_name};
use crate::rust::rules::support::{View, arguments, callee, receiver};
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "kebab-case")]
pub enum Condition {
    /// The sort is a statement of its own, as for a slice. A builder such as `WalkDir` hands itself on from its
    /// `sort_by_key` and has no `sort_by_cached_key`.
    SortedInPlace,
    /// A closure with one parameter; the `sort_by_key` of a map takes two.
    OneItem,
    /// Nothing but reads and calls known to have no effect, so it may run fewer times.
    Silent,
    /// Surely builds a string, a path or a list.
    Allocates,
}

/// Types whose clone copies what they hold on the heap.
const OWNERS: &[&str] = &[
    "String",
    "PathBuf",
    "OsString",
    "Vec<",
    "Box<str>",
    "BTreeMap<",
    "HashMap<",
    "Option<String>",
];

fn body(view: &View, closure: u32) -> Option<u32> {
    view.field(closure, "body")
        .filter(|_| view.kind(closure) == "closure_expression")
}

/// Whether every struct of the file that has a field of this name declares it with a type that owns heap memory.
fn is_owner_field(view: &View, name: &str) -> bool {
    let named = |node: &u32| {
        view.kind(*node) == "field_declaration"
            && view.field(*node, "name").is_some_and(|field| view.text(field) == name)
    };
    let mut fields = view
        .all()
        .filter(named)
        .filter_map(|node| view.field(node, "type"))
        .peekable();
    let owns = |ty: u32| {
        let written = view
            .text(ty)
            .replace("std::path::", "")
            .replace("std::ffi::", "")
            .replace("std::string::", "");
        OWNERS.iter().any(|owner| {
            if owner.ends_with('<') {
                written.starts_with(owner)
            } else {
                written == *owner
            }
        })
    };
    fields.peek().is_some() && fields.all(owns)
}

/// Whether a method that copies its receiver is called on a field that owns heap memory.
fn copies_field(view: &View, call: u32) -> bool {
    let field = receiver(view, call).filter(|on| view.kind(*on) == "field_expression");
    field
        .and_then(|on| view.field(on, "field"))
        .is_some_and(|name| is_owner_field(view, view.text(name)))
}

/// Whether a call follows a method that gives a part of a text, so that owning it copies the part.
fn cuts_text(view: &View, call: u32) -> bool {
    let cut = receiver(view, call).filter(|on| view.kind(*on) == "call_expression");
    cut.and_then(|cut| callee(view, cut))
        .is_some_and(|name| matches!(name, "trim" | "trim_start" | "trim_end"))
}

/// Whether the text that a method such as `to_lowercase` gives is a `String`, not the characters of one `char`.
fn is_of_text(view: &View, call: u32, key: u32) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at).filter(|_| at != key) {
        let is_read = view.kind(outer) == "field_expression" && view.field(outer, "value") == Some(at);
        let method = view
            .field(outer, "field")
            .filter(|_| is_read)
            .map(|name| view.text(name));
        if view.kind(outer) == "closure_expression" || matches!(method, Some("next" | "collect" | "eq" | "to_string")) {
            return view.kind(outer) == "closure_expression" && outer == key;
        }
        at = outer;
    }
    true
}

fn allocates(view: &View, node: u32, key: u32) -> bool {
    if view.kind(node) == "macro_invocation" {
        let is_filled = || {
            view.children(node)
                .last()
                .is_some_and(|items| !view.children(*items).is_empty())
        };
        return macro_name(view, node) == "format" || macro_name(view, node) == "vec" && is_filled();
    }
    if view.kind(node) != "call_expression" {
        return false;
    }
    let given = arguments(view, node).len();
    let Some(name) = callee(view, node).filter(|_| receiver(view, node).is_some()) else {
        return view
            .field(node, "function")
            .is_some_and(|called| view.text(called) == "String::from");
    };
    match name {
        "to_string" | "into_owned" | "to_path_buf" | "to_vec" | "concat" => given == 0,
        "to_lowercase" | "to_uppercase" => is_of_text(view, node, key),
        "collect" => {
            let called = view.field(node, "function").map_or("", |called| view.text(called));
            called.ends_with("::<String>") || called.contains("::<Vec<")
        }
        "to_owned" if cuts_text(view, node) => true,
        "clone" | "to_owned" | "to_ascii_lowercase" | "to_ascii_uppercase" => copies_field(view, node),
        "join" | "repeat" => given == 1,
        "replace" => given == 2,
        _ => false,
    }
}

/// Whether a block gives nothing: the body of a loop, or of a function without a return type.
fn gives_nothing(view: &View, block: u32) -> bool {
    view.parent(block).is_some_and(|owner| match view.kind(owner) {
        "for_expression" | "while_expression" => true,
        "function_item" => view.field(owner, "return_type").is_none(),
        _ => false,
    })
}

fn is_sorted_in_place(view: &View, list: u32) -> bool {
    let call = view.parent(list).and_then(|member| view.parent(member));
    call.and_then(|call| view.parent(call))
        .is_some_and(|outer| match view.kind(outer) {
            "expression_statement" => true,
            "block" => gives_nothing(view, outer),
            _ => false,
        })
}

/// Whether the parameters are one pattern. A `_` is no node of its own, so the text beside the pattern counts too.
fn takes_one(view: &View, parameters: u32) -> bool {
    let written = view
        .text(parameters)
        .trim_matches('|')
        .trim()
        .trim_end_matches(',')
        .trim_end();
    matches!(view.children(parameters), [only] if view.text(*only) == written)
}

fn is_key(view: &View, closure: u32, is_met: impl Fn(u32) -> bool) -> bool {
    body(view, closure).is_some_and(is_met)
}

impl Condition {
    pub fn is_met(self, view: &View, node: u32) -> bool {
        match self {
            Condition::SortedInPlace => is_sorted_in_place(view, node),
            Condition::OneItem => view
                .field(node, "parameters")
                .is_some_and(|parameters| takes_one(view, parameters)),
            Condition::Silent => is_key(view, node, |body| view.below(body).all(|part| is_pure(view, part))),
            Condition::Allocates => is_key(view, node, |body| {
                view.below(body).any(|part| allocates(view, part, node))
            }),
        }
    }
}
