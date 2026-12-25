//! `async-contexts.mts`, the other half: the function a call runs in, worker branches and start-up code.
use super::families::SYNCHRONOUS_CALLBACK_METHODS;
use super::followed::typed::{FrameworkTypes, is_typed_handler};
use super::handlers::is_nest_handler;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::module_values::Bindings;
use crate::typescript::rules::runtime::processes::resolve::symbol_references;
use crate::typescript::rules::security_values::{member_name, unwrapped, variable_of};
use crate::typescript::rules::support::nodes::enclosing_function;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const FUNCTIONS: &[&str] = &["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

/// Where a synchronous call blocks: an async function or a request handler.
pub struct Enclosing<'v> {
    pub is_async: bool,
    pub function: Node<'v>,
}

/// `isDirectlyIn`.
pub fn is_directly_in(node: Node, function: Node) -> bool {
    enclosing_function(node) == Some(function)
}

pub fn is_callback_of(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    call.list("arguments")
        .iter()
        .any(|argument| *argument == Some(function))
        && call.node("callee").is_some_and(|callee| {
            callee.is("MemberExpression")
                && member_name(callee).is_some_and(|name| SYNCHRONOUS_CALLBACK_METHODS.contains(&name.as_str()))
        })
}

/// `HandlerFacts`: what tells that a function handles requests.
pub struct HandlerFacts<'a> {
    pub handlers: &'a HashSet<u32>,
    pub nest_bindings: &'a Bindings,
    pub types: &'a FrameworkTypes,
}

/// `isRequestHandler`.
pub fn is_request_handler(function: Node, facts: &HandlerFacts) -> bool {
    facts.handlers.contains(&function.index)
        || is_nest_handler(function, facts.nest_bindings)
        || is_typed_handler(facts.types, function)
}

/// `enclosingContext`.
pub fn enclosing_context<'v>(call: Node<'v>, facts: &HandlerFacts) -> Option<Enclosing<'v>> {
    for function in call.ancestors().filter(|ancestor| FUNCTIONS.contains(&ancestor.kind())) {
        if function.flag("async") {
            return Some(Enclosing {
                is_async: true,
                function,
            });
        }
        if is_request_handler(function, facts) {
            return Some(Enclosing {
                is_async: false,
                function,
            });
        }
        if !is_callback_of(function) {
            return None;
        }
    }
    None
}

fn is_main_thread_test(test: Node, worker_bindings: &Bindings) -> bool {
    let target = unwrapped(test);
    if target.is("Identifier") {
        return target
            .name()
            .and_then(|name| worker_bindings.named.get(name.as_ref()))
            .is_some_and(|imported| imported == "isMainThread");
    }
    target.is("MemberExpression")
        && member_name(target).as_deref() == Some("isMainThread")
        && target.node("object").is_some_and(|object| {
            object.is("Identifier")
                && object
                    .name()
                    .is_some_and(|name| worker_bindings.namespaces.contains(name.as_ref()))
        })
}

fn worker_side<'v>(branching: Node<'v>, worker_bindings: &Bindings) -> Option<Node<'v>> {
    let test = unwrapped(branching.node("test")?);
    if test.is("UnaryExpression") && test.text("operator").as_deref() == Some("!") {
        return test
            .node("argument")
            .filter(|argument| is_main_thread_test(*argument, worker_bindings))
            .and_then(|_| branching.node("consequent"));
    }
    is_main_thread_test(test, worker_bindings)
        .then(|| branching.node("alternate"))
        .flatten()
}

/// `isWorkerBranch`: inside the side of an `isMainThread` test that runs on a worker thread.
pub fn is_worker_branch(node: Node, worker_bindings: &Bindings) -> bool {
    let mut previous = node;
    for current in node.ancestors() {
        if matches!(current.kind(), "IfStatement" | "ConditionalExpression")
            && worker_side(current, worker_bindings) == Some(previous)
        {
            return true;
        }
        previous = current;
    }
    false
}

fn is_exported(function: Node) -> bool {
    let declaration = if function.is("FunctionDeclaration") {
        Some(function)
    } else {
        function
            .parent()
            .and_then(|parent| parent.parent())
            .and_then(|up| up.parent())
    };
    declaration
        .and_then(|declaration| declaration.parent())
        .is_some_and(|parent| matches!(parent.kind(), "ExportNamedDeclaration" | "ExportDefaultDeclaration"))
}

pub fn bound_variable<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> Option<oxc_semantic::SymbolId> {
    let id = if function.is("FunctionDeclaration") {
        function.node("id")
    } else {
        let declarator = function
            .parent()
            .filter(|declarator| declarator.is("VariableDeclarator"))?;
        let is_const = declarator
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            == Some("const");
        declarator.node("id").filter(|id| is_const && id.is("Identifier"))
    }?;
    variable_of(env.scopes, id)
}

/// `callSites`: the functions that call this one, none when it may be called from anywhere.
fn call_sites<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> Option<Vec<Option<Node<'v>>>> {
    if let Some(call) = function
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(function))
    {
        return Some(vec![enclosing_function(call)]);
    }
    let variable = bound_variable(env, function)?;
    let initial: Vec<Node> = env
        .scopes
        .defs(variable)
        .into_iter()
        .filter(|definition| definition.kind == DefKind::Variable)
        .map(|definition| definition.name)
        .collect();
    let references: Vec<Node> = symbol_references(env, function, variable)
        .into_iter()
        .filter(|reference| !(reference.write && initial.contains(&reference.identifier)))
        .map(|reference| reference.identifier)
        .collect();
    let invoked = |identifier: &Node| {
        identifier
            .parent()
            .is_some_and(|call| call.is("CallExpression") && call.node("callee") == Some(*identifier))
    };
    let invoked_only = !is_exported(function) && !references.is_empty() && references.iter().all(invoked);
    invoked_only.then(|| {
        references
            .iter()
            .map(|identifier| enclosing_function(*identifier))
            .collect()
    })
}

/// `isStartupFunction`: every call to the function comes from code that runs once at start-up.
pub fn is_startup_function<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> bool {
    let mut seen = HashSet::new();
    let mut pending = vec![function];
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        if !seen.insert(current.index) {
            continue;
        }
        let Some(owners) = call_sites(env, current) else {
            return false;
        };
        pending.extend(owners.into_iter().flatten());
    }
    true
}
