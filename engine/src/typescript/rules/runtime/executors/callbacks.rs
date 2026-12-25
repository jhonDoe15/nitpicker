//! `error-callbacks.mts`, without the type checker: callbacks that settle a promise without reading their error.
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

fn error_parameter<'v>(function: Node<'v>) -> Option<Node<'v>> {
    let parameter = function.nodes("params").first().copied()?;
    let named = parameter.is("Identifier") && parameter.name().is_some_and(|name| ERROR_NAME.is_match(&name));
    named.then_some(parameter)
}

/// `isUnread`: the parameter's variable exists and nothing references it.
fn is_unread<'v>(env: Env<'_, '_, 'v>, function: Node<'v>, parameter: Node<'v>) -> bool {
    parameter_references(env, function, parameter).is_some_and(|references| references.is_empty())
}

/// `readsError`: the first parameter is named like an error and read.
pub fn reads_error<'v>(env: Env<'_, '_, 'v>, function: Node<'v>) -> bool {
    error_parameter(function).is_some_and(|parameter| !is_unread(env, function, parameter))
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
        let callee = callee.map(|callee| short_text(env.source, callee)).unwrap_or_default();
        for argument in source.call.nodes("arguments") {
            if !is_function_expression(Some(argument))
                || !resolve.references.iter().any(|reference| argument.contains(*reference))
            {
                continue;
            }
            let Some(parameter) = error_parameter(argument).filter(|parameter| is_unread(env, argument, *parameter))
            else {
                continue;
            };
            let name = parameter.name().map(|name| name.into_owned()).unwrap_or_default();
            findings.push(Finding {
                node: parameter,
                message: IGNORED_ERROR,
                name,
                callee: callee.clone(),
            });
        }
    }
    findings
}
