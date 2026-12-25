//! `no-wrapper-only-timeout`: a deadline that stops only a shell or a launcher. Ported from
//! `no-wrapper-only-timeout.mts`.
use super::launchers::{file_wrapper, is_compound, shell_wrapper};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::callees::callee_method;
use crate::typescript::rules::runtime::processes::calls::option_lookup::{
    OptionLookup, is_null_literal, literal_option, option_value,
};
use crate::typescript::rules::runtime::processes::calls::options_argument::options_argument;
use crate::typescript::rules::runtime::processes::calls::tracked::{Tracking, tracked};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_assertions::unowned_async::nodes::ModuleBindings;
use crate::typescript::rules::test_quality::test_calls::enclosing_function;
use crate::typescript::rules::test_runtime::per_test::subprocess::describe_subprocess;
use crate::typescript::rules::urls::values::SPACE;
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-wrapper-only-timeout";
const SHELL_FORMS: [&str; 2] = ["execSync", "exec"];
const FILE_FORMS: [&str; 6] = ["execFileSync", "execFile", "spawnSync", "spawn", "execa", "execaSync"];
const MESSAGE: &str = "The deadline of this call stops only the process it started, and that process is {{wrapper}}: a shell, a launcher or a script whose real work runs in a child of it. When the time runs out the wrapper dies, the call returns, and the child keeps running, holding CPU, memory, files and ports, and may still write into a folder the caller is deleting. Start the command without the wrapper (the executable and its arguments), or start it with detached: true and kill the whole group on timeout (process.kill(-child.pid) on POSIX, taskkill /T /F on Windows).";

static GROUP_KILL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&format!(r"(?i)process\.kill\({SPACE}*-|taskkill|tree-?kill")).expect("pattern"));

fn given(node: Option<Node>) -> bool {
    let Some(node) = node else { return false };
    if node.is("Identifier") {
        return !matches!(node.name().as_deref(), Some("undefined" | "Infinity"));
    }
    !is_null_literal(node)
}

fn has_deadline<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>) -> bool {
    let lookups = ["timeout", "signal", "cancelSignal"].map(|key| option_value(env, options, key));
    let [
        OptionLookup::Known(timeout),
        OptionLookup::Known(signal),
        OptionLookup::Known(cancel),
    ] = lookups
    else {
        return false;
    };
    let limit = timeout.and_then(|timeout| env.constant_number(env.resolve_constant(Some(timeout))));
    let timed = given(timeout) && limit.is_none_or(|limit| limit.is_finite() && limit > 0.0);
    timed || given(signal) || given(cancel)
}

/// `staticText`: a string literal, or a template with its parts joined by the separator, after constants.
fn static_text<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>, separator: &str) -> Option<String> {
    let value = env.resolve_constant(node)?;
    if value.is("Literal") {
        return if matches!(value.get("value"), Value::Text(..)) {
            value.text("value").map(|text| text.into_owned())
        } else {
            None
        };
    }
    if !value.is("TemplateLiteral") {
        return None;
    }
    let parts: Vec<String> = value
        .nodes("quasis")
        .into_iter()
        .map(|quasi| match quasi.get("value") {
            Value::Node(index) => quasi
                .view
                .at(index)
                .text("cooked")
                .map(|text| text.into_owned())
                .unwrap_or_default(),
            _ => String::new(),
        })
        .collect();
    Some(parts.join(separator))
}

fn shell_option_wrapper<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, options: Option<Node<'v>>) -> Option<String> {
    let shell = literal_option(env, options, "shell")?;
    let text = static_text(env, call.nodes("arguments").first().copied(), " X ").unwrap_or_default();
    let off = shell.get("value") == Value::Bool(false);
    (!off && is_compound(&text)).then(|| "a shell".to_string())
}

fn wrapper_of<'v>(
    env: Env<'_, '_, 'v>,
    call: Node<'v>,
    method: &str,
    bindings: &ModuleBindings,
    options: Option<Node<'v>>,
) -> Option<String> {
    if SHELL_FORMS.contains(&method) {
        return shell_wrapper(static_text(env, call.nodes("arguments").first().copied(), " X ").as_deref());
    }
    if !FILE_FORMS.contains(&method) {
        return None;
    }
    let subprocess = describe_subprocess(env.scopes, call, bindings);
    let command = subprocess.as_ref().and_then(|subprocess| subprocess.command.as_deref());
    let tokens = subprocess
        .as_ref()
        .map(|subprocess| subprocess.tokens.as_slice())
        .unwrap_or_default();
    file_wrapper(command, tokens).or_else(|| shell_option_wrapper(env, call, options))
}

/// `sourceCode.getText(scope)`: a program starts at its first token, after the comments before it.
fn scope_text<'s, 'v>(env: Env<'s, '_, 'v>, scope: Option<Node<'v>>, program: Node<'v>) -> &'s str {
    match scope {
        Some(function) => env.text(function),
        None => {
            let start = program
                .nodes("body")
                .first()
                .map_or(program.start(), |first| first.start());
            env.source
                .get(start as usize..program.end() as usize)
                .unwrap_or_default()
        }
    }
}

fn kills_group<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, options: Option<Node<'v>>, program: Node<'v>) -> bool {
    let detached =
        literal_option(env, options, "detached").is_some_and(|value| value.get("value") == Value::Bool(true));
    detached && GROUP_KILL.is_match(scope_text(env, enclosing_function(call), program))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    tracked(view.program(), Tracking::Plain, |node, bindings| {
        if !node.is("CallExpression")
            || node
                .nodes("arguments")
                .iter()
                .any(|argument| argument.is("SpreadElement"))
        {
            return;
        }
        let Some(method) = node.node("callee").and_then(|callee| callee_method(callee, bindings)) else {
            return;
        };
        let options = options_argument(env, node, SHELL_FORMS.contains(&method.as_str()));
        if !has_deadline(env, options) {
            return;
        }
        if let Some(wrapper) = wrapper_of(env, node, &method, bindings, options)
            && !kills_group(env, node, options, view.program())
        {
            found.push((node.start(), node.end(), MESSAGE.replace("{{wrapper}}", &wrapper)));
        }
    });
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
