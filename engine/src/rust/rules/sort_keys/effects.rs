//! Which parts of a sort key surely have no effect, so that the key may be built fewer times. A method is known by its
//! name, so the names that a type with inner state also uses (`replace` and `take` of a `Cell`, `next` of a counter,
//! `get` of a cache) need more than the name, and a function that is passed by name must be one of the standard library.
use crate::rust::rules::support::{View, arguments, callee, receiver};

/// Methods of the standard library without effects; a method of the project with another name is not known.
const PURE: &[&str] = &[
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
    "first",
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
    "max",
    "min",
    "nth",
    "parent",
    "partial_cmp",
    "path",
    "repeat",
    "rev",
    "skip",
    "split",
    "split_once",
    "split_whitespace",
    "starts_with",
    "strip_prefix",
    "strip_suffix",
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
/// Methods that call what they are given.
const CALLERS: &[&str] = &["all", "any", "filter", "filter_map", "map", "map_or"];
/// Methods that give a new iterator, whose `next` changes only that iterator.
const ITERATORS: &[&str] = &[
    "bytes",
    "chars",
    "components",
    "filter",
    "filter_map",
    "iter",
    "lines",
    "map",
    "rev",
    "skip",
    "split",
    "split_whitespace",
];
const PURE_FUNCTIONS: &[&str] = &[
    "Some",
    "Ok",
    "Err",
    "Reverse",
    "cmp::Reverse",
    "std::cmp::Reverse",
    "String::from",
    "Path::new",
    "String::new",
];
/// Types and traits of the standard library whose methods are passed by name, as in `.map(str::to_lowercase)`.
const LIBRARY: &[&str] = &[
    "char", "str", "Clone", "OsStr", "Path", "PathBuf", "String", "ToOwned", "ToString",
];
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

pub fn macro_name<'f>(view: &View<'f>, node: u32) -> &'f str {
    view.field(node, "macro")
        .map_or("", |name| view.text(name))
        .rsplit("::")
        .next()
        .unwrap_or_default()
}

/// Whether a value handed to a method cannot be a function of the project: a closure, whose body is checked like the
/// rest of the key, a function of the library, or a value where the method calls nothing.
fn is_pure_argument(view: &View, argument: u32, is_called: bool) -> bool {
    match view.kind(argument) {
        "closure_expression" => true,
        "identifier" | "scoped_identifier" => {
            let text = view.text(argument);
            let library = text
                .rsplit_once("::")
                .is_some_and(|(owner, name)| LIBRARY.contains(&owner) && PURE.contains(&name));
            library || PURE_FUNCTIONS.contains(&text) || !is_called && is_constant_or_local(view, text)
        }
        _ => !is_called || view.kind(argument).ends_with("_literal"),
    }
}

/// Whether a name is not that of a function: a constant, or a plain name that no function of the file has.
fn is_constant_or_local(view: &View, text: &str) -> bool {
    let name = text.rsplit("::").next().unwrap_or(text);
    let is_function = |node: u32| {
        view.kind(node) == "function_item" && view.field(node, "name").is_some_and(|own| view.text(own) == name)
    };
    let is_constant = name.chars().all(|letter| !letter.is_lowercase());
    is_constant || !text.contains("::") && !view.all().any(is_function)
}

fn is_pure_method(view: &View, call: u32, on: u32) -> bool {
    let given = arguments(view, call);
    let Some(name) = callee(view, call) else { return false };
    let is_known = match name {
        "replace" => given.len() == 2,
        "take" => given.len() == 1,
        "next" => view.kind(on) == "call_expression" && callee(view, on).is_some_and(|from| ITERATORS.contains(&from)),
        "map_or" => {
            return given.len() == 2 && is_pure_argument(view, given[1], true);
        }
        _ => PURE.contains(&name) || CALLERS.contains(&name),
    };
    is_known
        && given
            .iter()
            .all(|argument| is_pure_argument(view, *argument, CALLERS.contains(&name)))
}

/// Whether the arguments of a macro, which the tree holds as bare tokens, have no call that is not known and no block.
/// The lists inside are checked on their own.
fn has_pure_tokens(view: &View, tokens: u32) -> bool {
    let is_known = |name: &str| name.starts_with(char::is_uppercase) || PURE.contains(&name);
    let mut called = "";
    view.children(tokens).iter().all(|token| {
        let is_list = view.kind(*token) == "token_tree";
        let is_pure = !is_list
            || match view.text(*token).chars().next() {
                Some('(') => called.is_empty() || is_known(called),
                first => first == Some('['),
            };
        called = if view.kind(*token) == "identifier" {
            view.text(*token)
        } else {
            ""
        };
        is_pure
    })
}

pub fn is_pure(view: &View, node: u32) -> bool {
    match view.kind(node) {
        "macro_invocation" => PURE_MACROS.contains(&macro_name(view, node)),
        "token_tree" => has_pure_tokens(view, node),
        "call_expression" => match receiver(view, node) {
            Some(on) => is_pure_method(view, node, on),
            None => view
                .field(node, "function")
                .is_some_and(|called| PURE_FUNCTIONS.contains(&view.text(called))),
        },
        kind => !EFFECTS.contains(&kind),
    }
}
