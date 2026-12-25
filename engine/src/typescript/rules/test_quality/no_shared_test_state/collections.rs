//! A `const` list, map, set or object that one test changes and another reads is shared like a `let`.
use super::super::test_calls::{enclosing_function, resolve_function, test_callback};
use super::depends::{Step, depends};
use super::{callee_parts, identifier_name, is_top_level_or_suite_level};
use crate::typescript::rules::security_values::{is_function_node, variable_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, View};
use std::collections::{HashMap, HashSet};

const ARRAY_MUTATORS: &[&str] = &[
    "push",
    "pop",
    "shift",
    "unshift",
    "splice",
    "sort",
    "reverse",
    "fill",
    "copyWithin",
];
const MAP_MUTATORS: &[&str] = &["set", "delete", "clear"];
const SET_MUTATORS: &[&str] = &["add", "delete", "clear"];
const RESET_HOOKS: [&str; 2] = ["beforeEach", "afterEach"];
const LAST_HOOKS: [&str; 2] = ["beforeAll", "afterAll"];
const MAX_DEPTH: usize = 4;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Array,
    Map,
    Set,
    Object,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Place {
    Test(u32),
    ResetHook,
    Elsewhere,
}

#[derive(Default)]
struct Callbacks {
    tests: HashSet<u32>,
    reset_hooks: HashSet<u32>,
    last_hooks: HashSet<u32>,
}

fn kind_of(init: Node) -> Option<Kind> {
    match init.kind() {
        "ArrayExpression" => Some(Kind::Array),
        "ObjectExpression" => Some(Kind::Object),
        "TSAsExpression" | "TSSatisfiesExpression" | "TSNonNullExpression" => init.node("expression").and_then(kind_of),
        "NewExpression" => match identifier_name(init.node("callee"))?.as_str() {
            "Array" => Some(Kind::Array),
            "Map" => Some(Kind::Map),
            "Set" => Some(Kind::Set),
            _ => None,
        },
        _ => None,
    }
}

fn callbacks<'s>(view: &'s View, scopes: &Scopes<'_, 's>) -> Callbacks {
    let mut found = Callbacks::default();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        if let Some(test) = test_callback(scopes, call) {
            found.tests.insert(test.start());
            continue;
        }
        let Some(callee) = call.node("callee") else { continue };
        let name = callee_parts(callee).1.unwrap_or_default();
        let hooks = call.nodes("arguments").into_iter().filter_map(|argument| {
            let function = if is_function_node(argument) {
                Some(argument)
            } else {
                resolve_function(scopes, Some(argument))
            };
            function.map(|function| function.start())
        });
        if RESET_HOOKS.contains(&name.as_str()) {
            found.reset_hooks.extend(hooks);
        } else if LAST_HOOKS.contains(&name.as_str()) {
            found.last_hooks.extend(hooks);
        }
    }
    found
}

fn declared_name(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let declarator = function.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

/// The tests and hooks that run the code at `node`, through the functions of the file that hold it.
fn places<'s>(
    scopes: &Scopes<'_, 's>,
    callbacks: &Callbacks,
    node: Node<'s>,
    depth: usize,
    found: &mut HashSet<(Place, u32)>,
) {
    let mut holder = enclosing_function(node);
    while let Some(function) = holder {
        let start = function.start();
        if callbacks.tests.contains(&start) {
            found.insert((Place::Test(start), node.start()));
            return;
        }
        if callbacks.reset_hooks.contains(&start) || callbacks.last_hooks.contains(&start) {
            let hook = if callbacks.reset_hooks.contains(&start) {
                Place::ResetHook
            } else {
                Place::Elsewhere
            };
            found.insert((hook, node.start()));
            return;
        }
        if let Some(symbol) = declared_name(function).and_then(|id| variable_of(scopes, id)) {
            for reference in scopes.references(symbol).into_iter().filter(|reference| reference.read) {
                if depth < MAX_DEPTH {
                    places(scopes, callbacks, reference.identifier, depth + 1, found);
                }
            }
            return;
        }
        holder = enclosing_function(function);
    }
    found.insert((Place::Elsewhere, node.start()));
}

struct Use<'v> {
    /// The reference with the members read on it: `list.items.push` for `list`.
    path: Node<'v>,
    members: usize,
    method: Option<String>,
}

fn use_of(reference: Node) -> Use {
    let mut path = reference;
    let mut members = 0;
    while let Some(parent) = path
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(path))
    {
        path = parent;
        members += 1;
    }
    let called = path
        .parent()
        .is_some_and(|parent| parent.is("CallExpression") && parent.node("callee") == Some(path));
    let method = (called && members > 0)
        .then(|| identifier_name(path.node("property")))
        .flatten();
    Use { path, members, method }
}

fn writes_member(found: &Use) -> bool {
    let Some(parent) = found.path.parent().filter(|_| found.members > 0) else {
        return false;
    };
    match parent.kind() {
        "AssignmentExpression" => parent.node("left") == Some(found.path),
        "UpdateExpression" => true,
        "UnaryExpression" => parent.text("operator").as_deref() == Some("delete"),
        _ => false,
    }
}

fn mutates(kind: Kind, found: &Use) -> bool {
    let Some(method) = found.method.as_deref() else {
        return writes_member(found);
    };
    let mutators: &[&[&str]] = match kind {
        _ if found.members > 1 => &[ARRAY_MUTATORS, MAP_MUTATORS, SET_MUTATORS],
        Kind::Array => &[ARRAY_MUTATORS],
        Kind::Map => &[MAP_MUTATORS],
        Kind::Set => &[SET_MUTATORS],
        Kind::Object => &[],
    };
    mutators.iter().any(|names| names.contains(&method))
}

/// `cache.set(key, value)` in a function that answers from the cache when it can: a later test reads the same value.
fn memoizes(reference: Node, found: &Use) -> bool {
    if !matches!(found.method.as_deref(), Some("set" | "add")) {
        return false;
    }
    let Some(function) = enclosing_function(reference) else {
        return false;
    };
    let inner = function.descendants();
    let looks = inner.iter().any(|node| {
        let callee = node.node("callee").filter(|_| node.is("CallExpression"));
        let same = callee
            .and_then(|callee| callee.node("object"))
            .and_then(|object| object.name())
            == reference.name();
        same && matches!(
            callee.map(callee_parts).and_then(|parts| parts.1).as_deref(),
            Some("get" | "has")
        )
    });
    let answers = |node: &Node| node.is("IfStatement") && node.subtree().any(|part| part.is("ReturnStatement"));
    looks && inner.iter().any(answers)
}

fn assigns_into(reference: Node) -> bool {
    let Some(call) = reference.parent().filter(|parent| parent.is("CallExpression")) else {
        return false;
    };
    let object = call.node("callee").and_then(|callee| callee.node("object"));
    let assign = call.node("callee").map(callee_parts).and_then(|parts| parts.1);
    identifier_name(object).as_deref() == Some("Object")
        && assign.as_deref() == Some("assign")
        && call.list("arguments").first().copied().flatten() == Some(reference)
}

/// Whether the change ignores what it returns, so the statement reads nothing of the value.
fn discarded(found: &Use) -> bool {
    if found.method.is_none() {
        return true;
    }
    let call = found.path.parent();
    call.and_then(|call| call.parent())
        .is_some_and(|parent| matches!(parent.kind(), "ExpressionStatement" | "ArrowFunctionExpression"))
}

fn empties(found: &Use) -> bool {
    let parent = found.path.parent();
    match found.method.as_deref() {
        Some("clear") => true,
        Some("pop" | "shift") => in_loop(found.path),
        Some("splice") => {
            let first = parent.and_then(|call| call.list("arguments").first().copied().flatten());
            first.is_some_and(|first| {
                first.is("Literal") && first.get("value") == crate::typescript::rules::support::view::Value::Number(0.0)
            })
        }
        Some(_) => false,
        None => writes_member(found) && parent.is_some_and(|parent| parent.text("operator").as_deref() != Some("+=")),
    }
}

/// Nothing of the value is left: `clear()`, `splice(0)` or `length = 0`.
fn empties_whole(found: &Use) -> bool {
    match found.method.as_deref() {
        Some("clear" | "splice") => empties(found),
        Some(_) => false,
        None => writes_member(found) && identifier_name(found.path.node("property")).as_deref() == Some("length"),
    }
}

/// The property read first on the value: `user` of `state.user.name`.
fn property_of(reference: Node) -> Option<String> {
    let member = reference
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(reference))?;
    identifier_name(member.node("property").filter(|_| !member.flag("computed")))
}

/// `state.user = value`, which leaves nothing of the property an earlier test wrote.
fn sets_property(found: &Use) -> bool {
    let assigned = found
        .path
        .parent()
        .is_some_and(|parent| parent.text("operator").as_deref() == Some("="));
    found.members == 1 && assigned && writes_member(found)
}

fn in_loop(node: Node) -> bool {
    let boundary = enclosing_function(node);
    let inside = node.ancestors().take_while(|ancestor| Some(*ancestor) != boundary);
    inside
        .map(|ancestor| ancestor.kind())
        .any(|kind| matches!(kind, "WhileStatement" | "DoWhileStatement" | "ForStatement"))
}

fn in_finally(node: Node) -> bool {
    std::iter::successors(Some(node), |current| current.parent()).any(|current| {
        current
            .parent()
            .is_some_and(|parent| parent.is("TryStatement") && parent.node("finalizer") == Some(current))
    })
}

fn shared<'s>(scopes: &Scopes<'_, 's>, callbacks: &Callbacks, id: Node<'s>, kind: Kind) -> bool {
    let Some(symbol) = variable_of(scopes, id) else {
        return false;
    };
    let mut steps = Vec::new();
    for reference in scopes.references(symbol).into_iter().filter(|reference| reference.read) {
        let found = use_of(reference.identifier);
        let assigned = assigns_into(reference.identifier);
        let changes = assigned || mutates(kind, &found) && !memoizes(reference.identifier, &found);
        let emptying = changes && !assigned && empties(&found);
        let mut at: HashSet<(Place, u32)> = HashSet::new();
        places(scopes, callbacks, reference.identifier, 0, &mut at);
        if at.iter().any(|(place, _)| *place == Place::ResetHook) && (emptying || assigned) {
            return false;
        }
        for (place, position) in at {
            if let Place::Test(test) = place {
                let step = Step {
                    test,
                    changes,
                    whole: changes && !assigned && empties_whole(&found),
                    sets: sets_property(&found),
                    property: property_of(reference.identifier),
                    last: in_finally(reference.identifier),
                    read: !changes || !discarded(&found),
                };
                steps.push(((position, reference.identifier.start()), step));
            }
        }
    }
    steps.sort_by_key(|(order, _)| *order);
    depends(steps.into_iter().map(|(_, step)| step))
}

/// The declarators of the constant collections the tests of the file share.
pub fn shared_constants<'s>(
    view: &'s View,
    scopes: &Scopes<'_, 's>,
    reset: &HashSet<String>,
) -> Vec<(Node<'s>, String)> {
    let callbacks = callbacks(view, scopes);
    let mut kinds = HashMap::new();
    for node in view.nodes().filter(|node| node.is("VariableDeclaration")) {
        if node.text("kind").as_deref() != Some("const") || !is_top_level_or_suite_level(node) {
            continue;
        }
        for declarator in node.nodes("declarations") {
            if let Some(kind) = declarator.node("init").and_then(kind_of) {
                kinds.insert(declarator.start(), (declarator, kind));
            }
        }
    }
    let mut declared: Vec<_> = kinds.into_values().collect();
    declared.sort_by_key(|(declarator, _)| declarator.start());
    declared
        .into_iter()
        .filter_map(|(declarator, kind)| {
            let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
            let name = id.name()?.into_owned();
            (!reset.contains(&name) && shared(scopes, &callbacks, id, kind)).then_some((declarator, name))
        })
        .collect()
}
