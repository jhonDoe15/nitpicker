//! `no-buffered-growing-output`: output that grows with the project read through a fixed-size buffer. Ported from
//! `no-buffered-growing-output.mts`.
use super::growing_commands::growing_command;
use super::limits::{Limit, limit_of};
use super::output_uses::{OutputShape, Reads, output_reads, text_parsed_whole};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::{Env, is_function_node};
use crate::typescript::rules::runtime::processes::callees::callee_method;
use crate::typescript::rules::runtime::processes::calls::awaited::is_awaited;
use crate::typescript::rules::runtime::processes::calls::option_lookup::{literal_option, output_ignored};
use crate::typescript::rules::runtime::processes::calls::options_argument::options_argument;
use crate::typescript::rules::runtime::processes::calls::tracked::{Tracking, tracked};
use crate::typescript::rules::runtime::processes::resolve::{references_of, symbol_references};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::test_assertions::unowned_async::nodes::ModuleBindings;
use crate::typescript::rules::test_runtime::per_test::subprocess::describe_subprocess;

const RULE: &str = "no-buffered-growing-output";
const TEXT_CALLS: [&str; 2] = ["execSync", "execFileSync"];
const RESULT_CALLS: [&str; 5] = ["spawnSync", "execa", "execaSync", "execaCommand", "execaCommandSync"];
const CALLBACK_CALLS: [&str; 2] = ["exec", "execFile"];
const COMMAND_ONLY: [&str; 4] = ["execSync", "exec", "execaCommand", "execaCommandSync"];
const EXECA_DEFAULT: &str = "100,000,000 bytes";
const NODE_DEFAULT: &str = "1 MiB (1,048,576 bytes)";
const GROWING_OUTPUT: &str = "{{method}} keeps the whole output of this command in memory, up to {{limit}}, and the output grows with the project (a file listing, a diff, a log). Past the limit the child is killed and the call fails with ENOBUFS, so this works on small projects and fails on the first large one; raising the limit only moves the failure. Read the output as a stream (spawn and read stdout line by line, or pass a file descriptor in stdio), or have the command write to a file and read that.";
const SIZED_PARSE: &str = "{{method}} has a fixed maxBuffer of {{limit}}, and its whole output is parsed at once, so the limit is a cap on the size of the project. Past it the child is killed and the call fails with ENOBUFS. Read the output as a stream (spawn and read stdout line by line, or pass a file descriptor in stdio), or have the command write its report to a file and read that.";

enum Shape {
    Output(OutputShape),
    Callback,
}

fn last_callback(call: Node) -> Option<Node> {
    call.nodes("arguments")
        .last()
        .copied()
        .filter(|last| is_function_node(*last))
}

fn shape_of<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, method: &str) -> Option<Shape> {
    if TEXT_CALLS.contains(&method) {
        return Some(Shape::Output(OutputShape::Text));
    }
    if CALLBACK_CALLS.contains(&method) {
        if last_callback(call).is_some() {
            return Some(Shape::Callback);
        }
        return is_awaited(env, call).then_some(Shape::Output(OutputShape::Result));
    }
    RESULT_CALLS
        .contains(&method)
        .then_some(Shape::Output(OutputShape::Result))
}

fn callback_reads<'v>(env: Env<'_, '_, 'v>, call: Node<'v>) -> Reads {
    let none = Reads {
        read: false,
        parsed: false,
    };
    let Some(callback) = last_callback(call) else {
        return none;
    };
    let Some(output) = callback
        .list("params")
        .get(1)
        .copied()
        .flatten()
        .filter(|output| output.is("Identifier"))
    else {
        return none;
    };
    let own_name = callback
        .node("id")
        .filter(|id| callback.is("FunctionExpression") && id.name() == output.name());
    let Some(name) = output.name() else { return none };
    let references = match own_name {
        Some(id) => env
            .scopes
            .variable_named(id)
            .map(|symbol| symbol_references(env, id, symbol))
            .unwrap_or_default(),
        None => references_of(env, output, &name),
    };
    let uses: Vec<Node> = references
        .into_iter()
        .filter(|reference| reference.read || reference.as_type)
        .map(|reference| reference.identifier)
        .collect();
    Reads {
        read: !uses.is_empty(),
        parsed: uses.into_iter().any(|identifier| text_parsed_whole(env, identifier)),
    }
}

fn unbuffered<'v>(env: Env<'_, '_, 'v>, options: Option<Node<'v>>) -> bool {
    output_ignored(env, options)
        || literal_option(env, options, "buffer").is_some_and(|value| value.get("value") == Value::Bool(false))
}

fn buffer_limit<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, method: &str) -> Limit {
    let options = options_argument(env, call, COMMAND_ONLY.contains(&method));
    if unbuffered(env, options) {
        Limit::Unknown
    } else {
        limit_of(env, options)
    }
}

fn has_spread_arguments<'v>(env: Env<'_, '_, 'v>, node: Option<Node<'v>>) -> bool {
    let list = env.resolve_constant(node);
    list.is_some_and(|list| {
        list.is("ArrayExpression")
            && list
                .list("elements")
                .into_iter()
                .flatten()
                .any(|element| element.is("SpreadElement"))
    })
}

fn output_grows<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, method: &str, bindings: &ModuleBindings) -> bool {
    let Some(subprocess) = describe_subprocess(env.scopes, call, bindings) else {
        return false;
    };
    let command = call.nodes("arguments").first().copied();
    let shell_text = command
        .filter(|_| COMMAND_ONLY.contains(&method))
        .and_then(|command| env.resolve_constant(Some(command)))
        .map(|node| env.text(node));
    !has_spread_arguments(env, subprocess.args_node) && growing_command(&subprocess, shell_text)
}

fn check_call<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, bindings: &ModuleBindings) -> Option<String> {
    let method = call.node("callee").and_then(|callee| callee_method(callee, bindings))?;
    let shape = shape_of(env, call, &method)?;
    let limit = match buffer_limit(env, call, &method) {
        Limit::Unknown | Limit::Unbounded => return None,
        limit => limit,
    };
    let reads = match shape {
        Shape::Callback => callback_reads(env, call),
        Shape::Output(shape) => output_reads(env, call, shape),
    };
    if !reads.read {
        return None;
    }
    let text = match &limit {
        Limit::Sized(text) => text.as_str(),
        _ if method.starts_with("execa") => EXECA_DEFAULT,
        _ => NODE_DEFAULT,
    };
    let message = if output_grows(env, call, &method, bindings) {
        GROWING_OUTPUT
    } else if matches!(limit, Limit::Sized(_)) && reads.parsed {
        SIZED_PARSE
    } else {
        return None;
    };
    Some(message.replace("{{method}}", &method).replace("{{limit}}", text))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let mut found = Vec::new();
    tracked(
        view.program(),
        Tracking::PromisifiedImportsAndAliases,
        |node, bindings| {
            if node.is("CallExpression")
                && let Some(message) = check_call(env, node, bindings)
            {
                found.push((node.start(), node.end(), message));
            }
        },
    );
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
