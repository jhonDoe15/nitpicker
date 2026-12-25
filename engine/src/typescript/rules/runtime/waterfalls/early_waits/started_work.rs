//! `started-work.mts`: an awaited task started earlier in the same block, whose result is first used after
//! independent work.
use super::paths::{member_path, mentions, touches_owner};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::react::effects::declared_variables;
use crate::typescript::rules::runtime::catch_names::{defs_of, variable_references};
use crate::typescript::rules::runtime::walk::without_nested;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const MIN_GAP: usize = 3;
const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];
const CHEAP_RECEIVERS: [&str; 5] = ["console", "logger", "log", "Math", "JSON"];
const PLAIN_ACCESSORS: [&str; 7] = ["join", "log", "trace", "debug", "info", "warn", "error"];

pub struct EarlyWait<'v> {
    pub wait: Node<'v>,
    pub handle: Node<'v>,
    pub next: Node<'v>,
}

/// A task whose first use ends the wait's protection: a variable's reads, or a member path.
enum Task {
    Reads(Vec<(u32, u32)>),
    Member(String),
}

fn is_accessor(name: &str) -> bool {
    let prefixed = ["get", "is", "has"].iter().any(|prefix| {
        name.strip_prefix(prefix)
            .is_some_and(|rest| rest.chars().next().is_none_or(|first| first.is_ascii_uppercase()))
    });
    prefixed || PLAIN_ACCESSORS.contains(&name)
}

fn callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    let property = callee
        .node("property")
        .filter(|_| callee.is("MemberExpression") && !callee.flag("computed"))?;
    property.name().map(|name| name.into_owned())
}

fn member_root(start: Node) -> Node {
    let mut current = start;
    while let Some(object) = current.node("object").filter(|_| current.is("MemberExpression")) {
        current = object;
    }
    current
}

fn is_cheap_call(call: Node) -> bool {
    let Some(callee) = call.node("callee") else { return true };
    let receiver = callee
        .is("MemberExpression")
        .then(|| callee.node("object").map(member_root))
        .flatten();
    let named = receiver
        .filter(|receiver| receiver.is("Identifier"))
        .and_then(|receiver| receiver.name());
    is_accessor(&callee_name(callee).unwrap_or_else(|| "get".to_string()))
        || named.is_some_and(|name| CHEAP_RECEIVERS.contains(&name.as_ref()))
}

fn awaited_argument(statement: Node) -> Option<Node> {
    if !statement.is("VariableDeclaration") {
        return None;
    }
    let declarations = statement.nodes("declarations");
    let [declarator] = declarations.as_slice() else {
        return None;
    };
    declarator
        .node("init")
        .filter(|init| init.is("AwaitExpression"))?
        .node("argument")
}

fn awaited_task(statement: Node) -> Option<Node> {
    let argument = awaited_argument(statement)?;
    let named = argument.is("Identifier") || (argument.is("MemberExpression") && member_path(argument).is_some());
    named.then_some(argument)
}

fn started_earlier(env: Env<'_, '_, '_>, task: Node, block: Node) -> bool {
    let Some(name) = task.name() else { return false };
    let Some(symbol) = env.scopes.find_by_name(&name, task) else {
        return false;
    };
    let definitions = defs_of(env.scopes, symbol);
    let Some(declarator) = definitions
        .first()
        .map(|definition| definition.node)
        .filter(|node| node.is("VariableDeclarator"))
    else {
        return false;
    };
    let declaration = declarator.parent();
    declaration.is_some_and(|declaration| {
        declaration.text("kind").as_deref() == Some("const") && declaration.parent() == Some(block)
    }) && declarator
        .node("init")
        .is_some_and(|init| init.is("CallExpression") || init.is("NewExpression"))
}

fn member_start(statement: Option<Node>, path: &str) -> bool {
    let assignment = statement
        .filter(|statement| statement.is("ExpressionStatement"))
        .and_then(|statement| statement.node("expression"));
    assignment.is_some_and(|assignment| {
        assignment.is("AssignmentExpression")
            && assignment.text("operator").as_deref() == Some("=")
            && assignment.node("left").and_then(member_path).as_deref() == Some(path)
            && assignment
                .node("right")
                .is_some_and(|right| right.is("CallExpression") || right.is("NewExpression"))
    })
}

fn member_started_earlier(before: &[Node], handle: Node, path: &str) -> bool {
    let Some(start) = before.iter().rposition(|statement| mentions(*statement, path)) else {
        return false;
    };
    member_start(Some(before[start]), path)
        && !before[start + 1..]
            .iter()
            .any(|statement| touches_owner(*statement, handle))
}

fn reads_of(env: Env<'_, '_, '_>, symbols: &[SymbolId], anchor: Node) -> Vec<(u32, u32)> {
    let mut reads = Vec::new();
    for symbol in symbols {
        for reference in variable_references(env, anchor, *symbol) {
            let name = reference.identifier;
            let initializes = reference.write
                && defs_of(env.scopes, *symbol)
                    .iter()
                    .any(|definition| definition.name == name);
            if !initializes {
                reads.push((name.start(), name.end()));
            }
        }
    }
    reads
}

fn reads_any(statement: Node, reads: &[(u32, u32)]) -> bool {
    reads
        .iter()
        .any(|(start, end)| *start >= statement.start() && *end <= statement.end())
}

fn uses_task(task: &Task, handle: Node, statement: Node) -> bool {
    match task {
        Task::Reads(reads) => reads_any(statement, reads),
        Task::Member(path) => mentions(statement, path) || touches_owner(statement, handle),
    }
}

fn task_of<'v>(env: Env<'_, '_, 'v>, handle: Node<'v>, block: Node<'v>, index: usize) -> Option<Task> {
    if handle.is("MemberExpression") {
        let path = member_path(handle)?;
        let before = &block.nodes("body")[..index];
        return member_started_earlier(before, handle, &path).then_some(Task::Member(path));
    }
    if !started_earlier(env, handle, block) {
        return None;
    }
    let symbol = env.scopes.find_by_name(&handle.name()?, handle)?;
    Some(Task::Reads(reads_of(env, &[symbol], handle)))
}

fn does_work(statement: Node) -> bool {
    without_nested(statement, FUNCTIONS)
        .into_iter()
        .any(|node| node.is("CallExpression") && !is_cheap_call(node))
}

fn leaves(statement: Node) -> bool {
    without_nested(statement, FUNCTIONS).into_iter().any(|node| {
        matches!(
            node.kind(),
            "ReturnStatement" | "ThrowStatement" | "BreakStatement" | "ContinueStatement"
        )
    })
}

fn early_wait_at<'v>(env: Env<'_, '_, 'v>, wait: Node<'v>, index: usize, block: Node<'v>) -> Option<EarlyWait<'v>> {
    let handle = awaited_task(wait)?;
    let task = task_of(env, handle, block, index)?;
    let later = block.nodes("body").split_off(index + 1);
    let declarator = wait.nodes("declarations").first().copied()?;
    let symbols = declared_variables(env.scopes, declarator);
    let result = reads_of(env, &symbols, wait);
    let first_use = later.iter().position(|statement| reads_any(*statement, &result))?;
    let between = &later[..first_use];
    let independent = first_use >= MIN_GAP - 1
        && between.iter().any(|statement| does_work(*statement))
        && !between.iter().any(|statement| leaves(*statement))
        && !between.iter().any(|statement| uses_task(&task, handle, *statement));
    independent.then(|| EarlyWait {
        wait,
        handle,
        next: later[0],
    })
}

/// `earlyWaits`: the waits of a block that come before independent work.
pub fn early_waits<'v>(env: Env<'_, '_, 'v>, block: Node<'v>) -> Vec<EarlyWait<'v>> {
    let body = block.nodes("body");
    body.iter()
        .enumerate()
        .filter_map(|(index, wait)| early_wait_at(env, *wait, index, block))
        .collect()
}
