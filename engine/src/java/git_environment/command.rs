//! The git processes a Java file builds: `new ProcessBuilder(..)` with what is called on it, in its chain or on the
//! variable that holds it, and `Runtime.exec`.
use super::super::fields::Fields;
use super::super::helpers::{declarators, enclosing_method};
use crate::engine::source::{SourceFile, named_children, walk};
use tree_sitter::Node;

pub struct Run<'t> {
    pub node: Node<'t>,
    /// The arguments after `git`, `None` for one the file does not spell out.
    pub words: Vec<Option<String>>,
    /// The whole command of a form that takes one string.
    pub line: Option<String>,
    pub moved: bool,
}

/// Factories that hold the elements they are given.
const LISTS: [&str; 3] = ["List.of", "Arrays.asList", "new ArrayList<>"];

fn literal(file: &SourceFile, node: Node) -> Option<String> {
    (node.kind() == "string_literal").then(|| file.text_of(node).trim_matches('"').to_string())
}

fn arguments<'t>(call: Node<'t>) -> Vec<Node<'t>> {
    call.field("arguments").map(named_children).unwrap_or_default()
}

fn literals(file: &SourceFile, nodes: &[Node]) -> Vec<Option<String>> {
    nodes.iter().map(|node| literal(file, *node)).collect()
}

/// The elements of a list or array written in place: `List.of(..)`, `new ArrayList<>(List.of(..))`, `{..}`.
fn written(file: &SourceFile, node: Node) -> Option<Vec<Option<String>>> {
    match node.kind() {
        "array_initializer" => Some(literals(file, &named_children(node))),
        "array_creation_expression" => written(file, node.field("value")?),
        "method_invocation" | "object_creation_expression" => {
            let text = file.text_of(node).trim_start_matches("java.util.");
            if !LISTS.iter().any(|list| text.starts_with(list)) {
                return None;
            }
            let held = arguments(node);
            match held.as_slice() {
                [only] if only.kind() != "string_literal" => written(file, *only),
                _ => Some(literals(file, &held)),
            }
        }
        _ => None,
    }
}

/// The declaration of a name that is in force at a node: the last one before it in a block around it.
fn declared<'t>(file: &SourceFile, from: Node<'t>, name: &str) -> Option<Node<'t>> {
    let mut at = from;
    while let Some(outer) = at.parent() {
        let found = named_children(outer)
            .into_iter()
            .filter(|child| child.kind() == "local_variable_declaration" && child.start_byte() <= from.start_byte())
            .flat_map(declarators)
            .filter(|declarator| declarator.field("name").is_some_and(|named| file.text_of(named) == name))
            .last();
        if found.is_some() {
            return found;
        }
        at = outer;
    }
    None
}

/// The calls on a variable while it holds what it was declared with, in order, with those chained on them.
fn calls_on<'t>(file: &'t SourceFile, from: Node<'t>, name: &str) -> Vec<Node<'t>> {
    let declaration = declared(file, from, name);
    let scope = declaration
        .and_then(|declarator| declarator.parent()?.parent())
        .or_else(|| enclosing_method(from))
        .unwrap_or_else(|| file.tree.root_node());
    let mut found = Vec::new();
    walk(scope, |node| {
        let on = node.kind() == "method_invocation"
            && node.field("object").is_some_and(|object| file.text_of(object) == name)
            && declared(file, node, name) == declaration;
        if on {
            found.push(node);
            found.extend(chain(node).0);
        }
    });
    found
}

/// The words a variable holds: what it is declared with, then what is added to it.
fn held(file: &SourceFile, from: Node, name: &str) -> Vec<Option<String>> {
    let declaration = declared(file, from, name);
    let value = declaration.and_then(|declarator| declarator.field("value"));
    let mut words = value.and_then(|value| written(file, value)).unwrap_or_default();
    for call in calls_on(file, from, name) {
        let method = call.field("name").map(|method| file.text_of(method));
        match (method, arguments(call).first()) {
            (Some("add"), Some(word)) => words.push(literal(file, *word)),
            (Some("addAll"), Some(list)) => match written(file, *list) {
                Some(more) => words.extend(more),
                None => words.push(None),
            },
            _ => {}
        }
    }
    words
}

/// The words a command argument list spells: varargs, or one list or variable.
fn command_words(file: &SourceFile, from: Node, given: &[Node]) -> Vec<Option<String>> {
    match given {
        [only] if only.kind() == "identifier" => held(file, from, file.text_of(*only)),
        [only] if only.kind() != "string_literal" => written(file, *only).unwrap_or_default(),
        _ => literals(file, given),
    }
}

/// The method calls chained on a value, and the expression the chain ends in.
fn chain<'t>(from: Node<'t>) -> (Vec<Node<'t>>, Node<'t>) {
    let mut calls = Vec::new();
    let mut at = from;
    while let Some(outer) = at.parent().filter(|outer| {
        outer.kind() == "method_invocation" && outer.field("object") == Some(at)
    }) {
        calls.push(outer);
        at = outer;
    }
    (calls, at)
}

/// The name a declaration or assignment gives a value.
fn holder<'a>(file: &'a SourceFile, value: Node) -> Option<&'a str> {
    let parent = value.parent()?;
    let named = match parent.kind() {
        "variable_declarator" => parent.field("name")?,
        "assignment_expression" => parent.field("left")?,
        _ => return None,
    };
    Some(file.text_of(named))
}

/// Folders that are the current one.
const OWN_FOLDERS: [&str; 6] = ["null", "\"user.dir\"", "File(\".\")", "File(\"\")", "of(\".\")", "get(\".\")"];

fn is_elsewhere(file: &SourceFile, folder: Node) -> bool {
    let text = file.text_of(folder);
    !OWN_FOLDERS.iter().any(|own| text.contains(own))
}

fn builder<'t>(file: &'t SourceFile, node: Node<'t>) -> Vec<Run<'t>> {
    let (mut calls, end) = chain(node);
    if let Some(name) = holder(file, end) {
        calls.extend(calls_on(file, node, name));
    }
    let mut given_words = command_words(file, node, &arguments(node));
    let mut moved = false;
    for call in calls {
        let given = arguments(call);
        match call.field("name").map(|method| file.text_of(method)) {
            Some("command") if !given.is_empty() => given_words = command_words(file, call, &given),
            Some("directory") => moved |= given.first().is_some_and(|folder| is_elsewhere(file, *folder)),
            _ => {}
        }
    }
    let commands = match arguments(node).as_slice() {
        [only] if given_words.is_empty() && only.kind() == "identifier" => passed_in(file, node, file.text_of(*only)),
        _ => vec![given_words],
    };
    commands.into_iter().filter_map(|words| git(node, words, moved)).collect()
}

fn git<'t>(node: Node<'t>, mut words: Vec<Option<String>>, moved: bool) -> Option<Run<'t>> {
    let first = words.first().cloned().flatten();
    (first.as_deref() == Some("git")).then(|| Run { node, words: words.split_off(1), line: None, moved })
}

/// The commands the callers in the file pass to the array or varargs parameter a process is built from.
fn passed_in(file: &SourceFile, from: Node, name: &str) -> Vec<Vec<Option<String>>> {
    let Some(method) = enclosing_method(from) else { return Vec::new() };
    let parameters = method.field("parameters").map(named_children).unwrap_or_default();
    let first = parameters.first().is_some_and(|parameter| file.text_of(*parameter).ends_with(name));
    let Some(called) = method.field("name").filter(|_| first && parameters.len() == 1) else { return Vec::new() };
    let mut found = Vec::new();
    walk(file.tree.root_node(), |node| {
        let calls = node.kind() == "method_invocation"
            && node.field("name").is_some_and(|named| file.text_of(named) == file.text_of(called));
        if calls {
            found.push(literals(file, &arguments(node)));
        }
    });
    found
}

/// `exec(command)`, with a null environment and a folder where given: each of these keeps the parent's environment.
fn exec<'t>(file: &'t SourceFile, node: Node<'t>) -> Option<Run<'t>> {
    let given = arguments(node);
    let (command, moved) = match given.as_slice() {
        [command] => (command, false),
        [command, environment] if environment.kind() == "null_literal" => (command, false),
        [command, environment, folder] if environment.kind() == "null_literal" => (command, is_elsewhere(file, *folder)),
        _ => return None,
    };
    let runtime = node.field("object").is_some_and(|object| file.text_of(object).ends_with("getRuntime()"));
    if !runtime {
        return None;
    }
    if let Some(line) = literal(file, *command) {
        return Some(Run { node, words: Vec::new(), line: Some(line), moved });
    }
    git(node, command_words(file, node, &[*command]), moved)
}

/// Every git process the file builds.
pub fn commands(file: &SourceFile) -> Vec<Run<'_>> {
    let mut found = Vec::new();
    walk(file.tree.root_node(), |node| {
        match node.kind() {
            "object_creation_expression"
                if node.field("type").is_some_and(|kind| file.text_of(kind).ends_with("ProcessBuilder")) =>
            {
                found.extend(builder(file, node));
            }
            "method_invocation" if node.field("name").is_some_and(|name| file.text_of(name) == "exec") => {
                found.extend(exec(file, node));
            }
            _ => {}
        }
    });
    found
}
