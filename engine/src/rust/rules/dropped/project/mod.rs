//! The project's own functions by the path the crate model gives them, and the calls of them whose result is dropped.
mod quiet;

use super::form::Dropped;
use super::sinks::terminal;
use super::types::Types;
use crate::rust::bindings::is_async;
use crate::rust::crates::module_name;
use crate::rust::rules::crates::resolved;
use crate::rust::rules::support::{View, arguments, callee, receiver};
use quiet::{nothing_lost, only_writes, sets_once};
use std::collections::HashMap;
use std::path::Path;

const PLACES: &[&str] = &["room", "rooms", "channel", "channels", "chat", "chats"];
const CHAT: &[&str] = &["reply", "say", "send_reply", "send_msg", "send_message"];
/// Calls `no-ignored-global-init` reports.
const ONE_SHOT: &[&str] = &[
    "build_global",
    "set_logger",
    "set_boxed_logger",
    "set_global_default",
    "try_init",
];

/// Whether the name of a function says it sends a message to a chat; `reply_` covers `reply_fmt` and its like.
fn replies(name: &str) -> bool {
    CHAT.contains(&name) || name.starts_with("reply_")
}

/// Whether the parameters or the type of a function name a room, a channel or a chat.
fn speaks_of_chat(view: &View, types: &Types, function: u32) -> bool {
    let parameters = view.field(function, "parameters").map(|list| view.text(list));
    let held = owner(view, types, function).unwrap_or_default();
    let written = format!("{} {held}", parameters.unwrap_or_default());
    let spaced = written.chars().fold(String::new(), |mut words, letter| {
        if letter.is_uppercase() && words.ends_with(char::is_lowercase) {
            words.push(' ');
        }
        words.push(letter);
        words
    });
    spaced
        .split(|letter: char| !letter.is_alphabetic())
        .any(|word| PLACES.contains(&word.to_lowercase().as_str()))
}

#[derive(Clone)]
pub struct Target {
    path: String,
    /// The name the message gives the call.
    pub name: String,
    awaited: bool,
    spawned: bool,
    /// Whether the call is given the terminal to write to.
    to_terminal: bool,
}

/// What a function of the project gives back.
#[derive(Clone, Copy)]
struct Returns {
    fails: bool,
    /// Dropping its failure loses nothing: it sends, replies in a chat, or has logged it.
    nothing_lost: bool,
    /// It fails only when writing where its caller tells it to does.
    only_writes: bool,
    asynchronous: bool,
}

#[derive(Default)]
pub struct Definitions(HashMap<String, Returns>);

impl Definitions {
    /// Adds a function; of two with one path (`cfg` variants) both must fail for the path to.
    fn add(&mut self, path: String, returns: Returns) {
        let known = self.0.entry(path).or_insert(returns);
        known.fails &= returns.fails;
        known.nothing_lost &= returns.nothing_lost;
        known.only_writes &= returns.only_writes;
    }

    pub fn extend(&mut self, other: Definitions) {
        for (path, returns) in other.0 {
            self.add(path, returns);
        }
    }

    fn of(&self, target: &Target) -> Option<&Returns> {
        self.0
            .get(&target.path)
            .filter(|returns| target.spawned || returns.asynchronous == target.awaited)
    }

    pub fn fails(&self, target: &Target) -> bool {
        self.of(target).is_some_and(|returns| returns.fails) && !self.loses_nothing(target)
    }

    pub fn loses_nothing(&self, target: &Target) -> bool {
        self.of(target)
            .is_some_and(|returns| returns.nothing_lost || (returns.only_writes && target.to_terminal))
    }
}

/// The type of the `impl` around a node.
fn owner(view: &View, types: &Types, node: u32) -> Option<String> {
    let mut at = view.parent(node);
    while let Some(outer) = at {
        if view.kind(outer) == "impl_item" {
            return types.written(view.field(outer, "type")?);
        }
        at = view.parent(outer);
    }
    None
}

/// The inline modules around a node, after the file's module.
fn module_of(view: &View, file: &str, node: u32) -> String {
    let mut inline = Vec::new();
    let mut at = view.parent(node);
    while let Some(outer) = at {
        if view.kind(outer) == "mod_item"
            && let Some(name) = view.field(outer, "name")
        {
            inline.push(view.text(name).to_string());
        }
        at = view.parent(outer);
    }
    inline.push(file.to_string());
    inline.reverse();
    inline.join("::")
}

/// Whether a return type is a `Result` whose error tells something: not `fmt::Result`, which writing to a `String`
/// gives, nor the error of a channel.
fn fails(written: &str) -> bool {
    let last = written
        .split('<')
        .next()
        .unwrap_or_default()
        .rsplit("::")
        .next()
        .unwrap_or_default()
        .trim();
    last == "Result" && !written.contains("fmt::Result") && !written.contains("SendError")
}

pub fn definitions(view: &View, types: &Types) -> Definitions {
    let mut found = Definitions::default();
    let Some(file) = module_name(Path::new(&view.file.path)) else {
        return found;
    };
    for node in view.all().filter(|node| view.kind(*node) == "function_item") {
        let Some(name) = view.field(node, "name").map(|name| view.text(name)) else {
            continue;
        };
        let holder = view.parent(node).and_then(|list| view.parent(list));
        let method = holder.is_some_and(|holder| matches!(view.kind(holder), "impl_item" | "trait_item"));
        let under = if method {
            owner(view, types, node)
        } else {
            Some(module_of(view, &file, node))
        };
        let Some(under) = under else { continue };
        let returns = view.field(node, "return_type").is_some_and(|ty| fails(view.text(ty)));
        found.add(
            format!("{under}::{name}"),
            Returns {
                fails: returns,
                nothing_lost: returns
                    && ((replies(name) && speaks_of_chat(view, types, node))
                        || nothing_lost(view, types, node)
                        || sets_once(view, node)),
                only_writes: returns && only_writes(view, node),
                asynchronous: is_async(view, node),
            },
        );
    }
    found
}

/// The function of the project a call calls, when the file says which.
pub fn target(view: &View, types: &Types, call: u32, dropped: &Dropped) -> Option<Target> {
    if view.kind(call) != "call_expression" {
        return None;
    }
    let name = callee(view, call).filter(|name| !ONE_SHOT.contains(name))?;
    let function = view.field(call, "function")?;
    let written = view.text(function);
    let path = match receiver(view, call) {
        Some(value) if view.kind(value) == "self" => {
            format!("{}::{name}", owner(view, types, call)?)
        }
        Some(value) => format!("{}::{name}", types.of_value(value)?),
        None => match written.strip_prefix("Self::") {
            Some(rest) => format!("{}::{rest}", owner(view, types, call)?),
            None => resolved(view, function)?,
        },
    };
    let name = written.split_whitespace().collect::<String>();
    Some(Target {
        path,
        name,
        awaited: dropped.awaited,
        spawned: dropped.spawned,
        to_terminal: arguments(view, call)
            .iter()
            .any(|argument| terminal(view, types, *argument, 0)),
    })
}
