//! `no-single-folder-config-lookup`: looking for a tool config file in one folder and falling back to a default,
//! where the tool itself searches the parent folders.
use super::walk_up::{every_node, function_binding, searches_parents, walks_up};
use super::{first_argument, string_value};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::{enclosing_function, name_or_empty, unwrap};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-single-folder-config-lookup";
const MESSAGE: &str = "This looks for a config file the tool itself searches the parent folders for, in one folder only, and falls back to a default. A package covered by a config higher up (a workspace root) gets the default here. Look in the parent folders, up to the repository root, before falling back to the default.";
const CHECKS: [&str; 9] = [
    "existsSync",
    "statSync",
    "lstatSync",
    "accessSync",
    "stat",
    "lstat",
    "access",
    "pathExists",
    "pathExistsSync",
];
const READS: [&str; 2] = ["readFileSync", "readFile"];
const JOINS: [&str; 2] = ["join", "resolve"];
const TYPE_WRAPPERS: [&str; 4] = [
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];
const MAX_RESOLVE_DEPTH: usize = 8;

static CONFIG_NAMES: LazyLock<Regex> = LazyLock::new(|| {
    let names = [
        r"^(?:tsconfig|jsconfig)\.json$",
        r"^\.(?:eslintrc|babelrc|prettierrc)(?:\.[a-z]+)?$",
        r"^(?:eslint|babel|prettier)\.config\.[cm]?[jt]s$",
        r"^(?:pyproject\.toml|\.editorconfig)$",
    ];
    Regex::new(&names.join("|")).expect("pattern")
});
static ROOT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)root|repository|repo$").expect("pattern"));
static FILE_LIKE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9_./-]+\.[A-Za-z0-9_]+$").expect("pattern"));
static DEFAULT_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Z][A-Z0-9_]*$|^[a-z][A-Za-z0-9_]*Default|^default").expect("pattern"));
static DEFAULT_CALL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^default|Default").expect("pattern"));

/// What a branch ends with: `Some(None)` is a bare `return`.
type Outcome<'v> = Option<Option<Node<'v>>>;

fn last_name(node: Option<Node>) -> String {
    let target = node
        .map(|node| {
            if node.is("MemberExpression") {
                node.node("property")
            } else {
                Some(node)
            }
        })
        .flatten();
    name_or_empty(target)
}

fn is_default(node: Option<Node>) -> bool {
    let Some(node) = node else { return false };
    match node.kind() {
        "ObjectExpression" => !node.list("properties").is_empty(),
        "Literal" => node.text("value").is_some_and(|value| FILE_LIKE.is_match(&value)),
        "Identifier" | "MemberExpression" => DEFAULT_NAME.is_match(&last_name(Some(node))),
        "CallExpression" => DEFAULT_CALL.is_match(&last_name(node.node("callee"))),
        _ => false,
    }
}

fn is_nothing(node: Option<Node>) -> bool {
    let Some(node) = node else { return true };
    (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
        || node.is_null_value()
        || (node.is("Literal") && node.get("value") == Value::Bool(false))
}

fn last_statement(branch: Node) -> Option<Node> {
    if branch.is("BlockStatement") {
        branch.nodes("body").last().copied()
    } else {
        Some(branch)
    }
}

fn ending_outcome(last: Option<Node>) -> Outcome {
    let last = last?;
    if last.is("ReturnStatement") {
        return Some(last.node("argument"));
    }
    let assigned = last
        .node("expression")
        .filter(|expression| last.is("ExpressionStatement") && expression.is("AssignmentExpression"))?;
    Some(assigned.node("right"))
}

fn branch_outcome(branch: Option<Node>) -> Outcome {
    let branch = branch?;
    if matches!(
        branch.kind(),
        "BlockStatement" | "ReturnStatement" | "ExpressionStatement"
    ) {
        ending_outcome(last_statement(branch))
    } else {
        Some(Some(branch))
    }
}

fn constant_initializer<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>, depth: usize) -> Option<Node<'v>> {
    if !node.is("Identifier") || depth > MAX_RESOLVE_DEPTH {
        return None;
    }
    let definitions = scopes.defs(variable_of(scopes, node)?);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let constant = definition.kind == DefKind::Variable
        && definition
            .node
            .parent()
            .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"))
        && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    if constant { definition.node.node("init") } else { None }
}

fn resolve_constant<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> Node<'v> {
    let mut current = unwrap(node, &TYPE_WRAPPERS);
    let mut depth = 0;
    while let Some(next) = constant_initializer(scopes, current, depth) {
        current = unwrap(next, &TYPE_WRAPPERS);
        depth += 1;
    }
    current
}

fn joined_name(scopes: &Scopes, argument: Node) -> Option<String> {
    let joined = resolve_constant(scopes, argument);
    let arguments = joined.list("arguments");
    if !joined.is("CallExpression")
        || !JOINS.contains(&last_name(joined.node("callee")).as_str())
        || arguments.len() != 2
    {
        return None;
    }
    let file = arguments[1].map(|file| resolve_constant(scopes, file));
    let found = string_value(file)?;
    let root = ROOT_NAME.is_match(&last_name(arguments[0]));
    (!root && CONFIG_NAMES.is_match(&found)).then_some(found)
}

fn is_transparent_parent(node: Node) -> bool {
    node.is("AwaitExpression")
        || node.is("ChainExpression")
        || (node.is("UnaryExpression") && node.text("operator").as_deref() == Some("!"))
}

fn absent_target(call: Node) -> (Node, bool) {
    let mut node = call;
    let mut negations = 0;
    while let Some(parent) = node.parent().filter(|parent| is_transparent_parent(*parent)) {
        if parent.is("UnaryExpression") {
            negations += 1;
        }
        node = parent;
    }
    (node, negations % 2 == 1)
}

fn following_return(statement: Node) -> Outcome {
    let siblings = statement
        .parent()
        .filter(|parent| parent.is("BlockStatement"))
        .map(|parent| parent.nodes("body"))
        .unwrap_or_default();
    let next = siblings
        .iter()
        .position(|sibling| *sibling == statement)
        .and_then(|at| siblings.get(at + 1).copied());
    let ending = statement.node("consequent").and_then(last_statement);
    let returns = ending.is_some_and(|ending| ending.is("ReturnStatement"))
        && next.is_some_and(|next| next.is("ReturnStatement"));
    if returns { branch_outcome(next) } else { None }
}

fn absent_outcome(call: Node) -> Outcome {
    let (node, negated) = absent_target(call);
    let parent = node.parent()?;
    if parent.is("ConditionalExpression") && parent.node("test") == Some(node) {
        return branch_outcome(parent.node(if negated { "consequent" } else { "alternate" }));
    }
    if !(parent.is("IfStatement") && parent.node("test") == Some(node)) {
        return None;
    }
    if negated {
        branch_outcome(parent.node("consequent"))
    } else if parent.has("alternate") && parent.node("alternate").is_some() {
        branch_outcome(parent.node("alternate"))
    } else {
        following_return(parent)
    }
}

fn catch_outcome(call: Node) -> Outcome {
    let guarded = std::iter::once(call).chain(call.ancestors()).find(|node| {
        node.parent()
            .is_some_and(|parent| parent.is("TryStatement") && parent.node("block") == Some(*node))
    })?;
    let handler = guarded.parent()?.node("handler");
    branch_outcome(handler.and_then(|handler| handler.node("body")))
}

fn defaulting_parent(node: Node) -> Option<Node> {
    node.parent()
        .filter(|parent| parent.is("LogicalExpression") && parent.text("operator").as_deref() != Some("&&"))
}

fn is_defaulted_call(call: Node) -> bool {
    let mut current = call;
    let mut defaulted = false;
    while let Some(parent) = defaulting_parent(current) {
        defaulted = defaulted || (parent.node("left") == Some(current) && is_default(parent.node("right")));
        current = parent;
    }
    defaulted && !walks_up(current)
}

fn caller_falls_back_to_default(program: Node, call: Node) -> bool {
    let Some(called) = enclosing_function(call).and_then(function_binding) else {
        return false;
    };
    every_node(program).any(|node| {
        node.is("CallExpression")
            && node.node("callee").and_then(|callee| callee.name()).as_deref() == Some(called.as_str())
            && is_defaulted_call(node)
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let program = view.program();
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("CallExpression")) {
        let called = last_name(node.node("callee"));
        let is_read = READS.contains(&called.as_str());
        let Some(target) = first_argument(node).filter(|_| CHECKS.contains(&called.as_str()) || is_read) else {
            continue;
        };
        if joined_name(scopes, target).is_none() {
            continue;
        }
        let outcome = absent_outcome(node).or_else(|| if is_read { catch_outcome(node) } else { None });
        let Some(value) = outcome else { continue };
        let defaults = is_default(value) || (is_nothing(value) && caller_falls_back_to_default(program, node));
        if defaults && !searches_parents(program, node) {
            found.push((node.start(), node.end()));
        }
    }
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}
