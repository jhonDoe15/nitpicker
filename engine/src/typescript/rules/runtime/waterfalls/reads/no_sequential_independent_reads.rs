//! `no-sequential-independent-reads`: independent reads awaited one after another instead of together. Ported from
//! `no-sequential-independent-reads.mts`.
use super::read_calls::{Env, ReadStatement, looks_like_guard, read_statement, reads_earlier, runs_in_transaction};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::transactions::clients::opener_callback;
use crate::typescript::rules::transactions::units::WriteOptions;
use crate::typescript::rules::urls::values::source;
use std::borrow::Cow;

const RULE: &str = "no-sequential-independent-reads";
const LOOPS: [&str; 5] = [
    "ForOfStatement",
    "ForInStatement",
    "ForStatement",
    "WhileStatement",
    "DoWhileStatement",
];
const ITERATION_METHODS: [&str; 14] = [
    "map",
    "forEach",
    "flatMap",
    "filter",
    "reduce",
    "some",
    "every",
    "find",
    "findIndex",
    "reduceRight",
    "findLast",
    "findLastIndex",
    "sort",
    "toSorted",
];

fn is_iteration_callback(function: Node) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let arguments = call.nodes("arguments");
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    if !arguments.contains(&function) {
        return false;
    }
    let method = callee.node("property").and_then(|property| property.name());
    let maps_from = method.as_deref() == Some("from")
        && callee.node("object").and_then(|object| object.name()).as_deref() == Some("Array")
        && arguments.get(1) == Some(&function);
    maps_from || method.is_some_and(|method| ITERATION_METHODS.contains(&method.as_ref()))
}

/// `enclosingLoop(block) !== undefined`, for a file without types.
fn in_loop(block: Node) -> bool {
    let mut child = block;
    for parent in block.ancestors() {
        let body = ["body", "test", "update"]
            .iter()
            .any(|key| parent.node(key) == Some(child));
        if LOOPS.contains(&parent.kind()) && body {
            return true;
        }
        if is_function_node(parent) {
            return is_iteration_callback(parent);
        }
        child = parent;
    }
    false
}

fn independent_runs<'v>(statements: &[Node<'v>], env: &Env<'_, '_, 'v>) -> Vec<Vec<ReadStatement<'v>>> {
    let mut runs = Vec::new();
    let mut run: Vec<ReadStatement> = Vec::new();
    for statement in statements {
        let read = read_statement(*statement, env);
        match read {
            Some(read) if !looks_like_guard(&read, env.text) && !runs_in_transaction(&read, env.scopes) => {
                if reads_earlier(&read, &run, env.scopes) {
                    runs.push(std::mem::replace(&mut run, vec![read]));
                } else {
                    run.push(read);
                }
            }
            _ => runs.push(std::mem::take(&mut run)),
        }
    }
    runs.push(run);
    runs.into_iter().filter(|each| each.len() > 1).collect()
}

fn declared_name(read: &ReadStatement, text: &str) -> String {
    read.id
        .name()
        .map_or_else(|| source(text, read.id).to_string(), Cow::into_owned)
}

fn message(count: usize, names: &str) -> String {
    format!(
        "These {count} reads do not use each other's results but are awaited one after another, so the caller waits for the sum of their times instead of the longest one. Start them together: `const [{names}] = await Promise.all([...])`. An exception fits only when the order matters in a way the code does not show (a rate limit, a read that must see an earlier one's side effect, one shared connection)."
    )
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let options = WriteOptions::of(context, RULE);
    let env = Env {
        scopes,
        text: context.file.text,
        path: context.file.path,
        orms: &options.orms,
    };
    let mut found = Vec::new();
    for block in view.nodes().filter(|node| node.is("BlockStatement")) {
        if in_loop(block) || opener_callback(block).is_some() {
            continue;
        }
        for run in independent_runs(&block.nodes("body"), &env) {
            let names: Vec<String> = run.iter().map(|read| declared_name(read, env.text)).collect();
            found.push((
                run[0].statement.start(),
                run[0].statement.end(),
                message(run.len(), &names.join(", ")),
            ));
        }
    }
    for (start, end, text) in found {
        context.report_range(RULE, start, Some(end), text);
    }
}
