//! `error-callbacks.mts`: callbacks that settle a promise without reading their error.
use super::nodes::is_function_expression;
use super::sources::{Kind, PromiseExecutor, Settler, member_name, parameter_references, short_text};
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const PROMISE_METHODS: [&str; 3] = ["then", "catch", "finally"];

static ERROR_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^_*(?:e|err|error|ex|exc|exception)$|[a-z](?:Err|Error)$").expect("error name"));

/// A finding of `ignoredErrors`: the node, the message to fill and its `name` and `callee`.
pub struct Finding<'v> {
    pub node: Node<'v>,
    pub message: &'static str,
    pub name: String,
    pub callee: String,
}

pub const IGNORED_ERROR: &str = "This callback resolves the promise without checking its error argument `{{name}}`, so a failed `{{callee}}` resolves with missing data instead of rejecting. Branch on it first: `if ({{name}}) { reject({{name}}); return; }`, or use `util.promisify`, which rejects on the error by itself.";

pub const MISSING_ERROR_PARAMETER: &str = "This callback declares no parameters, but `{{callee}}` passes an error first, so a failure resolves the promise with missing data instead of rejecting. Take the error and branch on it: `(error, value) => { if (error) { reject(error); return; } resolve(value); }`, or use `util.promisify`, which rejects on the error by itself.";

pub const RESOLVES_WITH_ERROR: &str = "`{{name}}` is passed to `{{callee}}` as a callback whose first argument is an error, so a failure resolves the promise with the error as its value. Pass `(error) => (error ? reject(error) : resolve())`, or use `util.promisify`, which rejects on the error by itself.";

fn first_name(function: Node) -> Option<Node> {
    function
        .nodes("params")
        .first()
        .copied()
        .filter(|parameter| parameter.is("Identifier"))
}

/// `isErrorParameter`: named like an error, or of a type that can be one.
fn is_error_parameter(env: Env, parameter: Node) -> bool {
    parameter.name().is_some_and(|name| ERROR_NAME.is_match(&name))
        || env.scopes.ask(|types| types.is_error_parameter(parameter))
}

/// `isUnread`: the parameter's variable exists and nothing references it.
fn is_unread<'v>(env: Env<'_, '_, 'v>, function: Node<'v>, parameter: Node<'v>) -> bool {
    parameter_references(env, function, parameter).is_some_and(|references| references.is_empty())
}

/// `readsError`: the first parameter is an error and is read.
pub fn reads_error<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> bool {
    first_name(function)
        .is_some_and(|parameter| !is_unread(env, function, parameter) && is_error_parameter(env, parameter))
}

/// `callbackFinding`: a callback that settles the promise and leaves its error unread, or takes none.
fn callback_finding<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> Option<(Node<'v>, &'static str)> {
    if function.nodes("params").is_empty() {
        return env
            .scopes
            .ask(|types| types.is_passed_an_error(function))
            .then_some((function, MISSING_ERROR_PARAMETER));
    }
    let parameter = first_name(function).filter(|parameter| is_unread(env, function, *parameter))?;
    is_error_parameter(env, parameter).then_some((parameter, IGNORED_ERROR))
}

/// `argumentFinding`.
fn argument_finding<'v>(
    env: Env<'_, '_, 'v>,
    resolve: &Settler<'v>,
    argument: Node<'v>,
) -> Option<(Node<'v>, &'static str)> {
    let settles = resolve.references.iter().any(|reference| argument.contains(*reference));
    if is_function_expression(Some(argument)) {
        return if settles { callback_finding(env, argument) } else { None };
    }
    let is_resolve = settles && argument.is("Identifier");
    (is_resolve && env.scopes.ask(|types| types.is_passed_an_error(argument)))
        .then_some((argument, RESOLVES_WITH_ERROR))
}

/// `ignoredErrors`.
pub fn ignored_errors<'v>(
    env: Env<'_, '_, 'v>,
    found: &PromiseExecutor<'v>,
    resolve: &Settler<'v>,
) -> Vec<Finding<'v>> {
    let mut findings = Vec::new();
    for source in &found.sources {
        let callee = source.call.node("callee");
        let promise_method = callee
            .and_then(member_name)
            .is_some_and(|name| PROMISE_METHODS.contains(&name.as_str()));
        if source.kind != Kind::Callback || promise_method {
            continue;
        }
        let callee = callee.map_or_default(|callee| short_text(env.source, callee));
        for argument in source.call.nodes("arguments") {
            let Some((node, message)) = argument_finding(env, resolve, argument) else {
                continue;
            };
            let name = node.name().map(|name| name.into_owned()).unwrap_or_default();
            findings.push(Finding {
                node,
                message,
                name,
                callee: callee.clone(),
            });
        }
    }
    findings
}
