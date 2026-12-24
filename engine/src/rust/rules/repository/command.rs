//! The `Command::new("git")` of a file with what is called on it, in its chain or later on the variable that holds it.
use crate::rust::rules::support::{View, arguments, callee, receiver};

pub struct Run {
    pub node: u32,
    /// The arguments in order, `None` for one the file does not spell out; a single `None` when none is given here.
    pub words: Vec<Option<String>>,
    /// Whether `current_dir` names another folder than the package's own.
    pub moved: bool,
}

fn literal(view: &View, node: u32) -> Option<String> {
    let text = view.text(node);
    (view.kind(node) == "string_literal").then(|| text.trim_matches('"').to_string())
}

/// The elements of `[..]`, `&[..]` or `vec![..]` written in place.
fn elements(view: &View, node: u32) -> Option<Vec<Option<String>>> {
    match view.kind(node) {
        "reference_expression" => elements(view, view.field(node, "value")?),
        "array_expression" => Some(view.children(node).iter().map(|element| literal(view, *element)).collect()),
        _ => None,
    }
}

fn starts_git(view: &View, call: u32) -> bool {
    let Some(function) = view.field(call, "function") else { return false };
    let path = view.text(function);
    path.ends_with("Command::new")
        && arguments(view, call).first().and_then(|first| literal(view, *first)).as_deref() == Some("git")
}

/// The method calls chained on a value, innermost first, and the expression the chain ends in.
fn chain(view: &View, from: u32) -> (Vec<u32>, u32) {
    let mut calls = Vec::new();
    let mut at = from;
    while let Some(member) = view.parent(at).filter(|member| view.kind(*member) == "field_expression") {
        let Some(call) = view.parent(member).filter(|call| view.kind(*call) == "call_expression") else { break };
        calls.push(call);
        at = call;
    }
    (calls, at)
}

/// The later calls on the variable a `let` gives the command, in the block that declares it.
fn on_variable(view: &View, value: u32) -> Vec<u32> {
    let holder = view.parent(value).filter(|holder| view.kind(*holder) == "let_declaration");
    let Some(holder) = holder else { return Vec::new() };
    let name = view.field(holder, "pattern").map(|pattern| view.text(pattern));
    let Some((name, block)) = name.zip(view.parent(holder)) else { return Vec::new() };
    let root = |mut call: u32| {
        while let Some(on) = receiver(view, call) {
            if view.kind(on) != "call_expression" {
                return view.text(on) == name;
            }
            call = on;
        }
        false
    };
    let after = view.nodes[holder as usize].end;
    let rebound = view
        .below(block)
        .filter(|node| view.kind(*node) == "let_declaration" && view.nodes[*node as usize].start > after)
        .find(|node| view.field(*node, "pattern").is_some_and(|pattern| view.text(pattern) == name))
        .map(|node| view.nodes[node as usize].start);
    let held = |start: usize| start > after && rebound.is_none_or(|next| start < next);
    view.below(block)
        .filter(|node| view.kind(*node) == "call_expression" && held(view.nodes[*node as usize].start))
        .filter(|call| root(*call))
        .collect()
}

/// Whether the folder is not the package's own: `"."`, the current one, `CARGO_MANIFEST_DIR` or a name for it.
fn folder_is_elsewhere(view: &View, call: u32) -> bool {
    arguments(view, call).first().is_some_and(|folder| {
        let text = view.text(*folder).trim_start_matches('&');
        let own = ["\".\"", "CARGO_MANIFEST_DIR", "env::current_dir()"].iter().any(|own| text.contains(own));
        !own && !names_the_package_folder(&view.file.text, text)
    })
}

fn names_the_package_folder(source: &str, name: &str) -> bool {
    ["let ", "let mut ", "const ", "static "].iter().any(|keyword| {
        source.match_indices(&format!("{keyword}{name}")).any(|(at, declared)| {
            let rest = &source[at + declared.len()..];
            rest.starts_with([' ', ':', '=']) && rest.split(';').next().is_some_and(|value| value.contains("CARGO_MANIFEST_DIR"))
        })
    })
}

fn read(view: &View, node: u32) -> Run {
    let (mut calls, end) = chain(view, node);
    calls.extend(on_variable(view, end));
    let mut words = Vec::new();
    let mut moved = false;
    for call in calls {
        match callee(view, call) {
            Some("arg") => words.extend(arguments(view, call).first().map(|word| literal(view, *word))),
            Some("args") => match arguments(view, call).first().and_then(|list| elements(view, *list)) {
                Some(list) => words.extend(list),
                None => words.push(None),
            },
            Some("current_dir") => moved |= folder_is_elsewhere(view, call),
            _ => {}
        }
    }
    if words.is_empty() {
        words.push(None);
    }
    Run { node, words, moved }
}

/// Every `git` command the file makes.
pub fn commands(view: &View) -> Vec<Run> {
    let calls = view.all().filter(|node| view.kind(*node) == "call_expression" && starts_git(view, *node));
    calls.map(|node| read(view, node)).collect()
}
