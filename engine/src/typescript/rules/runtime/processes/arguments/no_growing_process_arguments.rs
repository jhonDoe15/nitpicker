//! `no-growing-process-arguments`: a list that grows with the project, passed as process arguments. Ported from
//! `no-growing-process-arguments.mts`.
use super::list_sources::{is_listing, is_path_delimiter, joined_list, resolved_value};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::bindings::subprocess_bindings;
use crate::typescript::rules::runtime::processes::callees::callee_method;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-growing-process-arguments";
const FILE_FORMS: [&str; 8] = [
    "spawn",
    "spawnSync",
    "execFile",
    "execFileSync",
    "fork",
    "execa",
    "execaSync",
    "execaNode",
];
const SHELL_FORMS: [&str; 4] = ["exec", "execSync", "execaCommand", "execaCommandSync"];
const FIX: &str = "Pass the list another way: an argument file (@args.txt for java, javac, tsc and many tools), standard input, a file-list option (--files-from), the CLASSPATH variable for a class path, or the list cut into chunks.";

fn argument_nodes<'v>(env: Env<'_, '_, 'v>, call: Node<'v>, method: &str) -> Vec<Node<'v>> {
    let arguments = call.list("arguments");
    let argument = |index: usize| arguments.get(index).copied().flatten();
    if SHELL_FORMS.contains(&method) {
        let command = resolved_value(env, argument(0));
        return command
            .filter(|command| command.is("TemplateLiteral"))
            .map(|command| command.nodes("expressions"))
            .unwrap_or_default();
    }
    let list = resolved_value(env, argument(1));
    list.filter(|list| list.is("ArrayExpression"))
        .map(|list| list.nodes("elements"))
        .unwrap_or_default()
}

fn problem<'v>(env: Env<'_, '_, 'v>, node: Node<'v>) -> Option<String> {
    if node.is("SpreadElement") {
        return is_listing(env, node.node("argument")).then(|| spread_listing());
    }
    let (list_node, separator) = joined_list(resolved_value(env, Some(node))?)?;
    let list = resolved_value(env, Some(list_node));
    let literal = list.is_some_and(|list| {
        list.is("ArrayExpression")
            && !list
                .list("elements")
                .into_iter()
                .flatten()
                .any(|element| element.is("SpreadElement") && is_listing(env, element.node("argument")))
    });
    ((is_path_delimiter(env, separator) && !literal) || is_listing(env, Some(list_node))).then(|| joined_list_message())
}

fn spread_listing() -> String {
    format!(
        "This spreads a file listing or glob result into the arguments of a child process. The operating system limits the command line (a few MiB on Linux, 32,767 characters on Windows), so the process does not start (E2BIG, \"Argument list too long\") once the project has enough files. {FIX}"
    )
}

fn joined_list_message() -> String {
    format!(
        "This joins a list that grows with the project (a class path, a path list, a file listing) into one argument of a child process. Linux limits a single argument to 128 KiB and Windows the whole command line to 32,767 characters, so the process does not start (E2BIG, \"Argument list too long\") once the project is large enough. {FIX}"
    )
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let bindings = subprocess_bindings(view.program());
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(method) = call.node("callee").and_then(|callee| callee_method(callee, &bindings)) else {
            continue;
        };
        if !(FILE_FORMS.contains(&method.as_str()) || SHELL_FORMS.contains(&method.as_str())) {
            continue;
        }
        for argument in argument_nodes(env, call, &method) {
            if let Some(message) = problem(env, argument) {
                found.push((argument.start(), argument.end(), message));
            }
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
