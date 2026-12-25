//! `no-wall-clock-elapsed`: a duration or timeout computed from `Date.now()` and friends, which jump with clock
//! corrections. Ported from `no-wall-clock-elapsed.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::catch_names::{declared_symbol, defs_of, variable_references};
use crate::typescript::rules::runtime::processes::resolve::forget_references;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

const RULE: &str = "no-wall-clock-elapsed";
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

static RECORDERS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("(?i)^(?:record|observe|timing|histogram|distribution|setTimeout)").expect("recorders")
});
static START_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)start|begin|began|t0").expect("start name"));
static GESTURE_LIMIT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)hold|tap|press|click|gesture|debounce|double").expect("gesture limit"));

fn is_date_new(node: Node) -> bool {
    node.is("NewExpression")
        && node
            .node("callee")
            .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Date"))
        && node.list("arguments").is_empty()
}

/// `isWallRead`: `Date.now()`, `new Date().getTime()`, `new Date().valueOf()` or `+new Date()`.
fn is_wall_read(node: Node) -> bool {
    if node.is("UnaryExpression") {
        return node.text("operator").as_deref() == Some("+") && node.node("argument").is_some_and(is_date_new);
    }
    let Some(callee) = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))
    else {
        return false;
    };
    let (Some(object), Some(property)) = (
        callee.node("object"),
        callee.node("property").filter(|property| property.is("Identifier")),
    ) else {
        return false;
    };
    let method = property.name();
    let method = method.as_deref();
    (object.is("Identifier") && object.name().as_deref() == Some("Date") && method == Some("now"))
        || (is_date_new(object) && matches!(method, Some("getTime" | "valueOf")))
}

fn initializer<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    let mut definitions = defs_of(scopes, scopes.variable_named(node)?);
    definitions.sort_by_key(|definition| (definition.kind != DefKind::Parameter, definition.name.start()));
    let first = definitions
        .first()
        .filter(|definition| definition.kind == DefKind::Variable)?;
    first.node.node("init")
}

fn is_wall_value<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    is_wall_read(node) || (node.is("Identifier") && initializer(scopes, node).is_some_and(is_wall_read))
}

fn difference_of(node: Node) -> Option<Node> {
    let parent = node.parent()?;
    (parent.is("BinaryExpression")
        && parent.text("operator").as_deref() == Some("-")
        && parent.node("right") == Some(node))
    .then_some(parent)
}

/// `calleeName` of the dropped-callback rule: the name of an identifier callee or of a member's property.
fn callee_name(node: Option<Node>) -> String {
    let Some(node) = node else { return String::new() };
    if node.is("Identifier") {
        return node.name().map(|name| name.into_owned()).unwrap_or_default();
    }
    node.node("property")
        .filter(|property| node.is("MemberExpression") && property.is("Identifier"))
        .and_then(|property| property.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

fn is_gesture_limit(binary: Node, node: Node) -> bool {
    let other = if binary.node("left") == Some(node) {
        binary.node("right")
    } else {
        binary.node("left")
    };
    GESTURE_LIMIT.is_match(&callee_name(other))
}

fn used_as_limit(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("BinaryExpression") {
        let relation = matches!(parent.text("operator").as_deref(), Some("<" | ">" | "<=" | ">="));
        return relation && !is_gesture_limit(parent, node);
    }
    parent.is("CallExpression")
        && parent.nodes("arguments").contains(&node)
        && RECORDERS.is_match(&callee_name(parent.node("callee")))
}

fn declared_variable<'s>(scopes: &Scopes<'_, 's>, declarator: Node<'s>) -> Option<oxc_semantic::SymbolId> {
    declared_symbol(scopes, declarator.node("id").filter(|id| id.is("Identifier"))?)
}

fn reads_of<'s>(env: Env<'_, '_, 's>, declarator: Node<'s>) -> Vec<Node<'s>> {
    let Some(symbol) = declared_variable(env.scopes, declarator) else {
        return Vec::new();
    };
    let references = variable_references(env, declarator, symbol);
    references
        .into_iter()
        .filter(|reference| reference.read || reference.as_type)
        .map(|reference| reference.identifier)
        .collect()
}

fn reaches_sink<'s>(env: Env<'_, '_, 's>, difference: Node<'s>) -> bool {
    if used_as_limit(difference) {
        return true;
    }
    let Some(parent) = difference.parent() else {
        return false;
    };
    let declared = parent.is("VariableDeclarator") && parent.node("id").is_some_and(|id| id.is("Identifier"));
    declared && reads_of(env, parent).into_iter().any(used_as_limit)
}

fn field_name(node: Node) -> Option<String> {
    let property = node.node("property")?;
    let this = node.node("object").is_some_and(|object| object.is("ThisExpression"));
    (node.is("MemberExpression") && this && !node.flag("computed") && property.is("Identifier"))
        .then(|| property.name().map(|name| name.into_owned()))
        .flatten()
}

fn check_local<'s>(env: Env<'_, '_, 's>, declarator: Node<'s>) -> Option<(Node<'s>, String)> {
    let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
    if !declarator.node("init").is_some_and(is_wall_read) {
        return None;
    }
    let differences: Vec<Option<Node>> = reads_of(env, declarator).into_iter().map(difference_of).collect();
    let pure = differences.iter().all(|difference| {
        difference
            .and_then(|difference| difference.node("left"))
            .is_some_and(|left| is_wall_value(env.scopes, left))
    });
    let sunk = differences
        .iter()
        .flatten()
        .any(|difference| reaches_sink(env, *difference));
    let inside = declarator
        .ancestors()
        .any(|ancestor| FUNCTIONS.contains(&ancestor.kind()));
    (pure && sunk && inside).then(|| (declarator, id.name().map(|name| name.into_owned()).unwrap_or_default()))
}

fn message(name: &str) -> String {
    format!(
        "`{name}` is read from the wall clock and the elapsed time is compared or recorded, but the clock jumps with NTP corrections, so a timeout fires early or never and a duration turns negative; use `performance.now()`."
    )
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    forget_references();
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found: Vec<(Node, String)> = Vec::new();
    let mut stamped: HashSet<String> = HashSet::new();
    let mut elapsed: Vec<(String, Node)> = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            "AssignmentExpression" => {
                let name = node.node("left").and_then(field_name);
                let stamps =
                    node.text("operator").as_deref() == Some("=") && node.node("right").is_some_and(is_wall_read);
                if let Some(name) = name.filter(|name| stamps && START_NAME.is_match(name)) {
                    stamped.insert(name);
                }
            }
            "BinaryExpression" => {
                let name = node
                    .node("right")
                    .and_then(field_name)
                    .filter(|_| node.text("operator").as_deref() == Some("-"));
                if let Some(name) = name.filter(|_| node.node("left").is_some_and(is_wall_read)) {
                    elapsed.push((name, node));
                }
            }
            "VariableDeclarator" => found.extend(check_local(env, node)),
            _ => {}
        }
    }
    found.extend(
        elapsed
            .into_iter()
            .filter(|(name, node)| stamped.contains(name) && reaches_sink(env, *node))
            .map(|(name, node)| (node, format!("this.{name}"))),
    );
    for (node, name) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message(&name));
    }
}
