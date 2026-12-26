//! The calls of `std` and `tokio` the rule knows, the places where a dropped error tells nothing, and the types both
//! are read from.
use super::branches::told;
use super::types::{Kind, Types, path, standard};
use crate::rust::rules::support::{View, arguments, callee, in_test, outer_function, receiver};

const FILE_FUNCTIONS: &[&str] = &["write", "rename", "copy", "hard_link"];
const GONE_OR_THERE: &[&str] = &[
    "remove_file",
    "remove_dir",
    "remove_dir_all",
    "create_dir",
    "create_dir_all",
];
const FILE_METHODS: &[&str] = &[
    "write",
    "write_all",
    "write_fmt",
    "write_vectored",
    "flush",
    "sync_all",
    "sync_data",
];
const COMMAND_METHODS: &[&str] = &["status", "output", "spawn"];
const WRITING: &[&str] = &["write", "writeln"];
const TERMINAL: &[&str] = &[
    "std::io::stdout",
    "std::io::stderr",
    "tokio::io::stdout",
    "tokio::io::stderr",
];
pub const SENDS: &[&str] = &["send", "try_send", "blocking_send", "unbounded_send"];
/// Crates whose types named `..Sender` are the sending end of a channel.
const CHANNELS: &[&str] = &[
    "std",
    "tokio",
    "futures",
    "futures_channel",
    "crossbeam",
    "crossbeam_channel",
    "flume",
    "async_channel",
];

/// The path of the function a call calls, when it is one of `std` or `tokio`.
pub fn path_of(view: &View, call: u32) -> Option<String> {
    if view.kind(call) != "call_expression" || receiver(view, call).is_some() {
        return None;
    }
    path(view, view.field(call, "function")?)
}

/// The first argument of `write!` or `writeln!`.
pub fn writer(view: &View, call: u32) -> Option<u32> {
    let name = view
        .field(call, "macro")
        .filter(|_| view.kind(call) == "macro_invocation")?;
    let name = view.text(name).rsplit("::").next()?;
    if !WRITING.contains(&name) {
        return None;
    }
    let list = *view.children(call).last()?;
    view.children(list).first().copied()
}

/// The name of a call the rule knows, and whether it is tokio's.
fn found(view: &View, types: &Types, call: u32) -> Option<(String, bool)> {
    if let Some(path) = path_of(view, call) {
        let (rest, tokio) = standard(&path)?;
        let name = rest.strip_prefix("fs::").filter(|name| FILE_FUNCTIONS.contains(name))?;
        return Some((format!("fs::{name}"), tokio));
    }
    if let Some(target) = writer(view, call) {
        let (kind, tokio) = types.kind(target, 0)?;
        return (kind == Kind::File).then(|| ("writing to the file".to_string(), tokio));
    }
    if view.kind(call) != "call_expression" {
        return None;
    }
    let name = callee(view, call)?;
    let (kind, tokio) = types.kind(receiver(view, call)?, 0)?;
    match kind {
        Kind::File if FILE_METHODS.contains(&name) => Some((format!("File::{name}"), tokio)),
        Kind::Command if COMMAND_METHODS.contains(&name) => {
            Some((format!("Command::{name}"), tokio && name != "spawn"))
        }
        _ => None,
    }
}

pub fn known(view: &View, types: &Types, call: u32) -> Option<String> {
    found(view, types, call).map(|(name, _)| name)
}

/// Whether the call gives a future, so its result is what `.await` gives.
pub fn is_tokio(view: &View, types: &Types, call: u32) -> bool {
    found(view, types, call).is_some_and(|(_, tokio)| tokio)
}

fn returns_error(view: &View, node: u32) -> bool {
    let text: String = view
        .text(node)
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .collect();
    ["returnErr(", "Err(", "bail!(", "anyhow::bail!("]
        .iter()
        .any(|start| text.starts_with(start))
}

/// Whether a closure is what a panic hook runs, which can return nothing.
fn hooked(view: &View, closure: u32) -> bool {
    let mut at = closure;
    while let Some(call) = view
        .parent(at)
        .filter(|list| view.kind(*list) == "arguments")
        .and_then(|list| view.parent(list))
    {
        let function = view.field(call, "function");
        if function
            .and_then(|function| path(view, function))
            .is_some_and(|path| path == "std::panic::set_hook")
        {
            return true;
        }
        at = call;
    }
    false
}

/// Whether a dropped error has no place to go: in `Drop` or a panic hook, which can return none, in a block that goes
/// on to return another error, or after the failure that led there was logged.
fn nowhere_to_go(view: &View, node: u32) -> bool {
    let dropping = outer_function(view, node).is_some_and(|function| {
        let holder = view.parent(function).and_then(|list| view.parent(list));
        let named = view
            .field(function, "name")
            .is_some_and(|name| view.text(name) == "drop");
        named
            && holder
                .and_then(|holder| view.field(holder, "trait"))
                .is_some_and(|of| view.text(of).ends_with("Drop"))
    });
    if dropping {
        return true;
    }
    let mut at = node;
    while let Some(holder) = view.parent(at) {
        if view.kind(holder) == "closure_expression" && hooked(view, holder) {
            return true;
        }
        if matches!(
            view.kind(holder),
            "function_item" | "closure_expression" | "async_block"
        ) {
            return false;
        }
        if view.kind(holder) == "block" {
            let siblings = view.children(holder);
            let from = siblings.iter().position(|sibling| *sibling == at).unwrap_or_default();
            if siblings.iter().skip(from + 1).any(|later| returns_error(view, *later)) {
                return true;
            }
            if told(view, holder, from) {
                return true;
            }
        }
        at = holder;
    }
    false
}

/// Whether a dropped error tells nothing where it is dropped.
pub fn excused(view: &View, at: u32) -> bool {
    in_test(view, at) || nowhere_to_go(view, at)
}

/// Whether a written type is the sending end of a channel.
pub fn is_channel(ty: &str) -> bool {
    let root = ty.split("::").next().unwrap_or_default();
    ty.ends_with("Sender") && CHANNELS.contains(&root)
}

/// Whether a value is the standard output or error, also locked, borrowed or kept in a name first.
pub fn terminal(view: &View, types: &Types, node: u32, depth: usize) -> bool {
    if depth > 8 {
        return false;
    }
    match view.kind(node) {
        "identifier" => types
            .given(node)
            .is_some_and(|given| terminal(view, types, given, depth + 1)),
        "reference_expression" => view
            .children(node)
            .last()
            .is_some_and(|inner| terminal(view, types, *inner, depth + 1)),
        "call_expression" => match receiver(view, node) {
            Some(inner) => callee(view, node) == Some("lock") && terminal(view, types, inner, depth + 1),
            None => path_of(view, node).is_some_and(|path| TERMINAL.contains(&path.as_str())),
        },
        _ => false,
    }
}

/// Whether a value is a `String` or a reference to one.
pub fn is_string(view: &View, types: &Types, target: u32) -> bool {
    let mut value = target;
    while matches!(
        view.kind(value),
        "reference_expression" | "unary_expression" | "parenthesized_expression"
    ) {
        let Some(inner) = view.children(value).last() else {
            return false;
        };
        value = *inner;
    }
    let made = types.given(value).filter(|_| view.kind(value) == "identifier");
    let written = made.and_then(|made| callee(view, made).zip(receiver(view, made)));
    let as_string = written.is_some_and(|(name, on)| match name {
        "to_string" => true,
        "to_owned" => matches!(view.kind(on), "string_literal" | "raw_string_literal"),
        _ => false,
    });
    types.of_value(value).map_or(as_string, |ty| {
        matches!(ty.as_str(), "String" | "std::string::String" | "alloc::string::String")
    })
}

/// Whether a node is a `let _ =` statement.
pub fn is_wildcard(view: &View, node: u32) -> bool {
    view.kind(node) == "let_declaration" && view.field(node, "pattern").is_none()
}

fn loses_nothing(view: &View, types: &Types, value: u32) -> bool {
    if let Some(target) = writer(view, value) {
        return terminal(view, types, target, 0) || is_string(view, types, target);
    }
    match view.kind(value) {
        "await_expression" => view
            .children(value)
            .first()
            .is_some_and(|inner| loses_nothing(view, types, *inner)),
        "call_expression" => {
            if let Some(path) = path_of(view, value) {
                return standard(&path).is_some_and(|(rest, _)| {
                    rest.strip_prefix("fs::")
                        .is_some_and(|name| GONE_OR_THERE.contains(&name))
                });
            }
            let Some(inner) = receiver(view, value) else {
                return false;
            };
            match callee(view, value) {
                Some("ok") => loses_nothing(view, types, inner),
                Some(name) if SENDS.contains(&name) => types.of_value(inner).is_some_and(|ty| is_channel(&ty)),
                Some("flush") => terminal(view, types, inner, 0),
                Some("inspect_err" | "map_err") => arguments(view, value)
                    .first()
                    .is_some_and(|closure| view.below(*closure).any(|node| view.kind(node) == "macro_invocation")),
                _ => false,
            }
        }
        _ => false,
    }
}

/// The `let _ =` statements of the file that lose nothing.
pub fn quiet(view: &View, types: &Types) -> Vec<u32> {
    let value = |node: u32| view.field(node, "value");
    view.all()
        .filter(|node| is_wildcard(view, *node))
        .filter(|node| {
            value(*node).is_some_and(|value| loses_nothing(view, types, value) || nowhere_to_go(view, *node))
        })
        .collect()
}
