//! What a file does with a `ProcessBuilder` between creating and starting it: the folder it sets, and whether anyone
//! takes variables out of its environment.
use super::command::{Commands, arguments};
use crate::engine::source::parent;
use crate::git_commands::Word;
use crate::java::helpers::{call_name, has_modifier};
use crate::java::types::expr::unwrap;
use regex::Regex;
use std::sync::LazyLock;
use tree_sitter::Node;

/// Calls on an environment that leave the inherited variables in it.
const KEEPING: &[&str] = &[
    "containsKey",
    "forEach",
    "get",
    "getOrDefault",
    "isEmpty",
    "put",
    "putAll",
    "putIfAbsent",
];

/// A folder below the current one, or next to it.
static NAMED_FOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(\+|,|\bresolve\()\s*"[^"]*\w[^"]*""#).expect("regex"));

static CURRENT_FOLDER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"\b(File|Files?|of|get)\s*\(\s*"\.?"\s*\)|"user\.dir"|^null$"#).expect("regex"));

/// Whether the text of a `-C` operand is the current folder itself.
pub fn is_current_folder(text: &str) -> bool {
    CURRENT_FOLDER.is_match(text) && !NAMED_FOLDER.is_match(text)
}

/// Whether the file may take variables out of a builder's environment: any use of `environment()` other than reading
/// and adding variables.
pub fn changes_an_environment(commands: &Commands) -> bool {
    commands
        .calls
        .get("environment")
        .into_iter()
        .flatten()
        .any(|call| !keeps(commands, *call))
}

fn keeps<'t>(commands: &Commands<'_, 't>, environment: Node<'t>) -> bool {
    let Some(holder) = parent(environment) else {
        return false;
    };
    match holder.kind() {
        "method_invocation" => keeps_variables(commands, holder),
        "variable_declarator" => holder
            .child_by_field_name("name")
            .is_some_and(|name| only_added_to(commands, name)),
        "expression_statement" => true,
        _ => false,
    }
}

/// Whether a call on an environment leaves the variables that name git's repository in it. A file that spells those out
/// is quiet already, so taking out any other name the file spells out does.
fn keeps_variables<'t>(commands: &Commands<'_, 't>, call: Node<'t>) -> bool {
    let name = call_name(commands.file, call);
    KEEPING.contains(&name) || (name == "remove" && commands.words(call).iter().all(is_spelled_out))
}

fn is_spelled_out(word: &Word) -> bool {
    match word {
        Word::Known(_) => true,
        Word::Any(elements) => !elements.is_empty() && elements.iter().flatten().all(is_spelled_out),
        _ => false,
    }
}

/// Whether every use of the variable holding an environment reads or adds a variable.
fn only_added_to<'t>(commands: &Commands<'_, 't>, name: Node<'t>) -> bool {
    uses(commands, name, name.end_byte()).into_iter().all(|used| {
        parent(used).is_some_and(|call| {
            call.kind() == "method_invocation"
                && call.child_by_field_name("object") == Some(used)
                && keeps_variables(commands, call)
        })
    })
}

/// The reads of a variable in its method from a byte on, up to the next value it is given.
fn uses<'t>(commands: &Commands<'_, 't>, name: Node<'t>, from: usize) -> Vec<Node<'t>> {
    let text = commands.file.text_of(name);
    let mut found = Vec::new();
    let mut until = usize::MAX;
    crate::engine::source::walk(commands.around(name), |node| {
        if node.kind() != "identifier" || node.start_byte() < from || commands.file.text_of(node) != text {
            return;
        }
        let holder = parent(node);
        let is = |field: &str| holder.is_some_and(|holder| holder.child_by_field_name(field) == Some(node));
        let kind = holder.map_or("", |holder| holder.kind());
        let written = (kind == "variable_declarator" && is("name")) || (kind == "assignment_expression" && is("left"));
        if written {
            until = until.min(node.start_byte());
        } else if !(kind == "method_invocation" && is("name")) && kind != "field_access" {
            found.push(node);
        }
    });
    found.retain(|used| used.start_byte() < until);
    found
}

/// What the calls on a builder set: its folders, and the command where `command(..)` replaces the one it is made with.
#[derive(Default)]
struct Settings<'t> {
    folders: Vec<Node<'t>>,
    command: Option<Node<'t>>,
}

/// A builder as the file leaves it.
pub struct Built<'t> {
    /// The call that gives its command.
    pub command: Node<'t>,
    /// Whether it runs in another folder.
    pub moved: bool,
}

/// The end of a chain of builder calls, with what it sets; `None` for the end when the chain starts the process.
fn chained<'t>(commands: &Commands<'_, 't>, from: Node<'t>, settings: &mut Settings<'t>) -> Option<Node<'t>> {
    let mut end = from;
    while let Some(call) = parent(end).filter(|up| up.child_by_field_name("object") == Some(end)) {
        let given = arguments(call);
        match call_name(commands.file, call) {
            "directory" => settings.folders.extend(given),
            "command" if !given.is_empty() => settings.command = Some(call),
            "start" | "environment" => return None,
            _ => {}
        }
        end = call;
    }
    Some(end)
}

/// The builder a creation makes; `None` when other code gets it and may change it.
pub fn built<'t>(commands: &Commands<'_, 't>, creation: Node<'t>) -> Option<Built<'t>> {
    let mut settings = Settings::default();
    if let Some(end) = chained(commands, creation, &mut settings)
        && !followed(commands, end, &mut settings)?
    {
        return None;
    }
    let moved = settings.folders.iter().any(|folder| is_elsewhere(commands, *folder));
    Some(Built {
        command: settings.command.unwrap_or(creation),
        moved,
    })
}

/// Whether every use of a builder that is not started right away is in sight, with what those uses set on it.
fn followed<'t>(commands: &Commands<'_, 't>, end: Node<'t>, settings: &mut Settings<'t>) -> Option<bool> {
    let holder = parent(end)?;
    let name = match holder.kind() {
        "variable_declarator" => holder.child_by_field_name("name"),
        "assignment_expression" => holder
            .child_by_field_name("left")
            .filter(|left| left.kind() == "identifier"),
        _ => None,
    };
    let Some(name) = name else {
        return Some(stays(commands, end));
    };
    let mut used = uses(commands, name, end.end_byte()).into_iter();
    Some(used.all(|used| chained(commands, used, settings) != Some(used) || stays(commands, used)))
}

/// Whether a builder handed on here only reaches code of this file, where nothing changes an environment.
fn stays<'t>(commands: &Commands<'_, 't>, builder: Node<'t>) -> bool {
    let Some(holder) = parent(builder) else { return false };
    match holder.kind() {
        "argument_list" => parent(holder).is_some_and(|call| {
            call.kind() == "method_invocation" && !commands.declared(call_name(commands.file, call)).is_empty()
        }),
        "return_statement" => has_modifier(commands.around(builder), "private"),
        "expression_statement" | "parenthesized_expression" => true,
        _ => false,
    }
}

/// Whether a folder is not the project's own.
pub fn is_elsewhere<'t>(commands: &Commands<'_, 't>, folder: Node<'t>) -> bool {
    let named = (folder.kind() == "identifier")
        .then(|| commands.declarator(folder))
        .flatten();
    let value = named
        .and_then(|declared| declared.child_by_field_name("value"))
        .map_or(folder, unwrap);
    !CURRENT_FOLDER.is_match(commands.file.text_of(value))
}
