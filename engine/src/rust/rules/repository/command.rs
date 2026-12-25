//! What a file does with a `Command` between building and running it: its words, the folder it sets, and whether
//! variables are taken out of its environment.
use super::words::Commands;
use crate::git_commands::{Helpers, Word, filled};
use crate::rust::rules::support::{View, arguments, callee, outer_function, receiver};
use regex::Regex;
use std::sync::LazyLock;

/// Calls that run the command or turn it into something else.
const ENDING: &[&str] = &["assert", "exec", "ok", "output", "spawn", "status", "unwrap"];
/// Calls that take inherited variables out.
const CLEARING: &[&str] = &["env_clear", "env_remove"];

/// Calls that set a command up and keep its environment.
const KEEPING: &[&str] = &[
    "arg",
    "arg0",
    "args",
    "by_ref",
    "creation_flags",
    "current_dir",
    "env",
    "envs",
    "gid",
    "groups",
    "kill_on_drop",
    "pre_exec",
    "process_group",
    "raw_arg",
    "stderr",
    "stdin",
    "stdout",
    "timeout",
    "uid",
    "write_stdin",
];

static CURRENT_FOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^&?((Path|PathBuf)::(new|from)\()?"\.?"\)?$|CARGO_MANIFEST_DIR|\bcurrent_dir\(\)"#).expect("regex")
});

/// Macros that only read what they are given.
static PRINTING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\w+::)*(e?println?|format|panic|debug|info|trace|warn|error)!").expect("regex"));

/// A folder below the package's own, or next to it.
static NAMED_FOLDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(,|\bjoin\()\s*"[^"]*\w[^"]*""#).expect("regex"));

/// Whether the text of a `-C` operand is the package's folder or the current one itself.
pub fn is_current_folder(text: &str) -> bool {
    CURRENT_FOLDER.is_match(text) && !NAMED_FOLDER.is_match(text)
}

/// How many helpers that hand a command out are followed.
const DEPTH: usize = 3;

/// A command as the file builds it.
pub struct Built {
    pub words: Vec<Word>,
    /// Whether it runs in another folder.
    pub moved: bool,
    /// Where its words stand.
    pub place: u32,
}

/// The builder calls on a command, in order, and whether the file keeps the caller's variables in it.
struct Chain {
    links: Vec<u32>,
    /// The end of the chain, unless it runs the command.
    end: Option<u32>,
}

fn chained(view: &View, from: u32) -> Chain {
    let mut links = Vec::new();
    let mut end = from;
    loop {
        let call = view
            .parent(end)
            .filter(|access| view.kind(*access) == "field_expression");
        let call = call
            .and_then(|access| view.parent(access))
            .filter(|call| receiver(view, *call) == Some(end));
        let Some(call) = call else {
            return Chain { links, end: Some(end) };
        };
        if callee(view, call).is_some_and(|name| ENDING.contains(&name)) {
            return Chain { links, end: None };
        }
        links.push(call);
        end = call;
    }
}

/// Whether the node is `Command::new(..)`, also under the name an import gives `Command`.
pub fn creates(view: &View, call: u32) -> bool {
    let function = view
        .field(call, "function")
        .filter(|function| view.kind(*function) == "scoped_identifier");
    let made = function.and_then(|function| view.text(function).strip_suffix("::new"));
    made.is_some_and(|made| {
        let name = made.rsplit("::").next().unwrap_or_default();
        name == "Command" || (name.ends_with("Command") && view.text(0).contains(&format!("Command as {name}")))
    })
}

/// The commands `creation` starts, one for each call of the helper that hands it out; none when inherited variables
/// are taken out of it, or when code that is not in this file gets it and may do so.
pub fn built(commands: &Commands, creation: u32) -> Vec<Built> {
    let words = arguments(commands.view, creation)
        .iter()
        .map(|program| commands.word(*program))
        .collect();
    grown(
        commands,
        creation,
        Built {
            words,
            moved: false,
            place: creation,
        },
        DEPTH,
    )
}

/// What the calls on a command from a node on make of it.
fn grown(commands: &Commands, from: u32, mut command: Built, depth: usize) -> Vec<Built> {
    let view = commands.view;
    let mut chain = chained(view, from);
    let mut reached = Vec::new();
    if let Some(end) = chain.end {
        match variable(view, end) {
            Some(name) => {
                for used in uses(view, name, end) {
                    let more = chained(view, used);
                    reached.extend(more.end);
                    chain.links.extend(more.links);
                }
            }
            None => reached.push(end),
        }
    }
    let ways: Vec<Way> = reached.into_iter().map(|end| way(commands, end)).collect();
    let cleaned = chain
        .links
        .iter()
        .any(|link| callee(view, *link).is_some_and(|name| may_clean(commands, *link, name)));
    if cleaned || ways.contains(&Way::Leaves) {
        return Vec::new();
    }
    for link in chain.links {
        let given = arguments(view, link);
        match (callee(view, link), &given[..]) {
            (Some("arg"), [word]) => command.words.push(commands.word(*word)),
            (Some("args"), [list]) => command.words.extend(commands.list(*list)),
            (Some("current_dir"), [folder]) => command.moved |= is_elsewhere(commands, *folder),
            _ => {}
        }
    }
    if !ways.contains(&Way::HandedOut) {
        return vec![command];
    }
    let calls = if depth > 0 {
        commands.calls(command.place)
    } else {
        Vec::new()
    };
    if calls.is_empty() {
        command.words.push(Word::Unknown);
        return vec![command];
    }
    let continued = |call: u32| {
        let words = filled(commands, &command.words, command.place, call);
        grown(
            commands,
            call,
            Built {
                words,
                moved: command.moved,
                place: call,
            },
            depth - 1,
        )
    };
    calls.into_iter().flat_map(continued).collect()
}

/// The variable a value is given to.
fn variable(view: &View, value: u32) -> Option<u32> {
    let holder = view.parent(value)?;
    let name = match view.kind(holder) {
        "let_declaration" => view.field(holder, "pattern"),
        "assignment_expression" => view.field(holder, "left"),
        _ => None,
    };
    name.filter(|name| view.kind(*name) == "identifier")
}

/// The reads of a variable after the statement that gives it a command, up to the next value it is given.
fn uses(view: &View, name: u32, value: u32) -> Vec<u32> {
    let Some(function) = outer_function(view, name) else {
        return Vec::new();
    };
    let text = view.text(name);
    let after = view.nodes[value as usize].end;
    let mut found = Vec::new();
    for node in view.below(function) {
        if view.kind(node) != "identifier" || view.nodes[node as usize].start < after || view.text(node) != text {
            continue;
        }
        let given = view.parent(node).is_some_and(|holder| match view.kind(holder) {
            "let_declaration" => view.field(holder, "pattern") == Some(node),
            "assignment_expression" => view.field(holder, "left") == Some(node),
            _ => false,
        });
        if given {
            break;
        }
        found.push(node);
    }
    found
}

/// Where a command goes after the calls on it.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    /// It stays in code of this file that keeps its environment.
    Stays,
    /// The private function around it returns it.
    HandedOut,
    /// Code of another file gets it, or code that takes variables out.
    Leaves,
}

fn way(commands: &Commands, command: u32) -> Way {
    let view = commands.view;
    let mut at = command;
    while let Some(holder) = view.parent(at) {
        match view.kind(holder) {
            "reference_expression" => at = holder,
            "arguments" => {
                let helper = view.parent(holder).and_then(|call| callee(view, call));
                let declared = helper.map(|name| commands.declared(name)).unwrap_or_default();
                let kept = !declared.is_empty() && declared.iter().all(|function| keeps(view, *function));
                return if kept { Way::Stays } else { Way::Leaves };
            }
            "expression_statement" => return Way::Stays,
            "token_tree"
                if view
                    .parent(holder)
                    .is_some_and(|made| PRINTING.is_match(view.text(made))) =>
            {
                return Way::Stays;
            }
            "block" | "return_expression" if is_private_result(commands, holder) => return Way::HandedOut,
            _ => return Way::Leaves,
        }
    }
    Way::Leaves
}

/// Whether a call takes inherited variables out: `env_clear()`, or `env_remove(..)` of a name that is not written out.
/// A file that writes out the names of git's repository variables is quiet already.
fn cleans(view: &View, call: u32) -> bool {
    let other = |name: &u32| view.kind(*name) == "string_literal";
    let cleaning = callee(view, call).is_some_and(|name| CLEARING.contains(&name));
    cleaning && !arguments(view, call).first().is_some_and(other)
}

/// Whether a call on a command cleans its environment, or is a method of another file that may.
fn may_clean(commands: &Commands, call: u32, name: &str) -> bool {
    if CLEARING.contains(&name) {
        return cleans(commands.view, call);
    }
    let declared = commands.declared(name);
    !KEEPING.contains(&name)
        && (declared.is_empty() || !declared.iter().all(|function| keeps(commands.view, *function)))
}

fn keeps(view: &View, function: u32) -> bool {
    !view
        .below(function)
        .any(|node| view.kind(node) == "call_expression" && cleans(view, node))
}

/// Whether the function around a node, which hands out a command, is private, and no code of the file takes
/// variables out of a command.
fn is_private_result(commands: &Commands, node: u32) -> bool {
    let view = commands.view;
    let public = |function: u32| {
        view.children(function)
            .iter()
            .any(|part| view.kind(*part) == "visibility_modifier")
    };
    outer_function(view, node).is_some_and(|function| !public(function)) && keeps(view, 0)
}

fn is_elsewhere(commands: &Commands, folder: u32) -> bool {
    let view = commands.view;
    let named = if view.kind(folder) == "reference_expression" {
        view.children(folder).last().copied()
    } else {
        None
    };
    let named = named.unwrap_or(folder);
    let value = (view.kind(named) == "identifier")
        .then(|| commands.value(named))
        .flatten()
        .unwrap_or(folder);
    !CURRENT_FOLDER.is_match(view.text(value))
}
