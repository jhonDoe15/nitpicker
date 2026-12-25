//! The conditions on the key of a sort: a closure over one item, without effects, that builds a value on the heap.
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

/// Methods of the standard library without effects; a method of the project with another name is not known.
const PURE: &[&str] = &[
    "all",
    "any",
    "as_bytes",
    "as_deref",
    "as_os_str",
    "as_path",
    "as_ref",
    "as_slice",
    "as_str",
    "bytes",
    "chars",
    "clone",
    "cloned",
    "cmp",
    "collect",
    "components",
    "concat",
    "contains",
    "copied",
    "count",
    "display",
    "ends_with",
    "eq",
    "extension",
    "file_name",
    "file_stem",
    "filter",
    "filter_map",
    "first",
    "get",
    "into_owned",
    "into_string",
    "is_empty",
    "is_none",
    "is_some",
    "iter",
    "join",
    "last",
    "len",
    "lines",
    "map",
    "map_or",
    "max",
    "min",
    "next",
    "nth",
    "parent",
    "partial_cmp",
    "path",
    "repeat",
    "replace",
    "rev",
    "skip",
    "split",
    "split_once",
    "split_whitespace",
    "starts_with",
    "strip_prefix",
    "strip_suffix",
    "take",
    "to_ascii_lowercase",
    "to_ascii_uppercase",
    "to_lowercase",
    "to_owned",
    "to_path_buf",
    "to_str",
    "to_string",
    "to_string_lossy",
    "to_uppercase",
    "to_vec",
    "trim",
    "trim_end",
    "trim_end_matches",
    "trim_start",
    "trim_start_matches",
    "unwrap",
    "unwrap_or",
    "unwrap_or_default",
    "zip",
];
const PURE_FUNCTIONS: &[&str] =
    &["Some", "Ok", "Err", "Reverse", "cmp::Reverse", "std::cmp::Reverse", "String::from", "Path::new", "String::new"];
const PURE_MACROS: &[&str] = &["format", "matches", "vec"];
const EFFECTS: &[&str] = &[
    "assignment_expression",
    "async_block",
    "await_expression",
    "compound_assignment_expr",
    "mutable_specifier",
    "return_expression",
    "unsafe_block",
];
/// Types whose clone copies what they hold on the heap.
const OWNERS: &[&str] =
    &["String", "PathBuf", "OsString", "Vec<", "Box<str>", "BTreeMap<", "HashMap<", "Option<String>"];

fn body(view: &View, closure: u32) -> Option<u32> {
    view.field(closure, "body").filter(|_| view.kind(closure) == "closure_expression")
}

fn macro_name<'f>(view: &View<'f>, node: u32) -> &'f str {
    view.field(node, "macro").map_or("", |name| view.text(name)).rsplit("::").next().unwrap_or_default()
}

fn is_pure(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "macro_invocation" => PURE_MACROS.contains(&macro_name(view, node)),
        "call_expression" if receiver(view, node).is_some() => {
            callee(view, node).is_some_and(|name| PURE.contains(&name))
        }
        "call_expression" => {
            view.field(node, "function").is_some_and(|called| PURE_FUNCTIONS.contains(&view.text(called)))
        }
        kind => !EFFECTS.contains(&kind),
    }
}

/// Whether every struct of the file that has a field of this name declares it with a type that owns heap memory.
fn is_owner_field(view: &View, name: &str) -> bool {
    let named = |node: &u32| {
        view.kind(*node) == "field_declaration"
            && view.field(*node, "name").is_some_and(|field| view.text(field) == name)
    };
    let mut fields = view.all().filter(named).filter_map(|node| view.field(node, "type")).peekable();
    let owns = |ty: u32| {
        let written = view.text(ty).replace("std::path::", "").replace("std::ffi::", "").replace("std::string::", "");
        OWNERS.iter().any(|owner| if owner.ends_with('<') { written.starts_with(owner) } else { written == *owner })
    };
    fields.peek().is_some() && fields.all(owns)
}

/// Whether a method that copies its receiver is called on a field that owns heap memory.
fn copies_field(view: &View, call: u32) -> bool {
    let field = receiver(view, call).filter(|on| view.kind(*on) == "field_expression");
    field.and_then(|on| view.field(on, "field")).is_some_and(|name| is_owner_field(view, view.text(name)))
}

/// Whether the text that a method such as `to_lowercase` gives is a `String`, not the characters of one `char`.
fn is_of_text(view: &View, call: u32, key: u32) -> bool {
    let mut at = call;
    while let Some(outer) = view.parent(at).filter(|_| at != key) {
        let is_read = view.kind(outer) == "field_expression" && view.field(outer, "value") == Some(at);
        let method = view.field(outer, "field").filter(|_| is_read).map(|name| view.text(name));
        if view.kind(outer) == "closure_expression" || matches!(method, Some("next" | "collect" | "eq" | "to_string")) {
            return view.kind(outer) == "closure_expression" && outer == key;
        }
        at = outer;
    }
    true
}

fn allocates(view: &View, node: u32, key: u32) -> bool {
    if view.kind(node) == "macro_invocation" {
        return macro_name(view, node) == "format";
    }
    if view.kind(node) != "call_expression" {
        return false;
    }
    let given = arguments(view, node).len();
    let Some(name) = callee(view, node).filter(|_| receiver(view, node).is_some()) else {
        return view.field(node, "function").is_some_and(|called| view.text(called) == "String::from");
    };
    match name {
        "to_string" | "into_owned" | "to_path_buf" | "to_vec" | "concat" => given == 0,
        "to_lowercase" | "to_uppercase" => is_of_text(view, node, key),
        "clone" | "to_owned" | "to_ascii_lowercase" | "to_ascii_uppercase" => copies_field(view, node),
        "join" | "repeat" => given == 1,
        "replace" => given == 2,
        _ => false,
    }
}

fn is_sorted_in_place(view: &View, list: u32) -> bool {
    let call = view.parent(list).and_then(|member| view.parent(member));
    call.and_then(|call| view.parent(call)).is_some_and(|outer| view.kind(outer) == "expression_statement")
}

fn is_key(view: &View, closure: u32, is_met: impl Fn(u32) -> bool) -> bool {
    body(view, closure).is_some_and(is_met)
}

impl Condition {
    pub fn is_met(self, view: &View, node: u32) -> bool {
        match self {
            Condition::SortedInPlace => is_sorted_in_place(view, node),
            Condition::OneItem => {
                view.field(node, "parameters").is_some_and(|parameters| view.children(parameters).len() == 1)
            }
            Condition::Silent => is_key(view, node, |body| view.below(body).all(|part| is_pure(view, part))),
            Condition::Allocates => is_key(view, node, |body| view.below(body).any(|part| allocates(view, part, node))),
        }
    }
}
