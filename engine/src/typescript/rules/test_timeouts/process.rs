//! `require-test-process-timeout`: a synchronous child process call in a test with no positive timeout. Ported from
//! `require-test-process-timeout.mts`; the timeout its suggestion adds is the `timeout` setting.
use super::process_fix::process_timeout_fix;
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::forget_references;
use crate::typescript::rules::runtime::processes::timeouts::deadline::{lacks_deadline, options_argument};
use crate::typescript::rules::runtime::processes::timeouts::keys::member_name;
use crate::typescript::rules::support::fixes::{Fixes, Suggestion};
use crate::typescript::rules::support::scope::{Def, DefKind};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_assertions::unowned_async::nodes::{
    ModuleBindings, imported_callee_name, module_bindings,
};

const RULE: &str = "require-test-process-timeout";
const CHILD_PROCESS: [&str; 2] = ["child_process", "node:child_process"];
const SYNC_METHODS: [&str; 3] = ["spawnSync", "execSync", "execFileSync"];

fn shadowed_require(env: Env, symbol_defs: &[Def]) -> bool {
    let Some(definition) = symbol_defs
        .first()
        .filter(|definition| definition.kind == DefKind::Variable)
    else {
        return false;
    };
    let callee = definition
        .node
        .node("init")
        .filter(|init| init.is("CallExpression"))
        .and_then(|init| init.node("callee"));
    callee.is_some_and(|callee| {
        callee.is("Identifier")
            && callee.name().as_deref() == Some("require")
            && env
                .scopes
                .variable_named(callee)
                .is_some_and(|symbol| !env.scopes.defs(symbol).is_empty())
    })
}

fn method_of(env: Env, callee: Node, bindings: &ModuleBindings) -> Option<String> {
    let member = callee.is("MemberExpression");
    let identifier = if member { callee.node("object")? } else { callee };
    if !identifier.is("Identifier") {
        return None;
    }
    let symbol = env.scopes.variable_named(identifier)?;
    if !env
        .scopes
        .scope_of(symbol)
        .is_some_and(|(_, block)| block.is("Program"))
    {
        return None;
    }
    let definitions = env.scopes.defs(symbol);
    if shadowed_require(env, &definitions) {
        return None;
    }
    if env.scopes.references(symbol).iter().any(|reference| {
        reference.write
            && !definitions
                .iter()
                .any(|definition| definition.name == reference.identifier)
    }) {
        return None;
    }
    if member && bindings.namespaces.contains(identifier.name()?.as_ref()) {
        member_name(callee)
    } else {
        imported_callee_name(callee, bindings)
    }
}

pub fn check(context: &mut Context) {
    forget_references();
    report_missing(context);
    forget_references();
}

fn report_missing(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let Some(timeout) = context
        .setting(&format!("{RULE}.timeout"))
        .and_then(|value| value.parse::<u64>().ok())
    else {
        return;
    };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let bindings = module_bindings(view.program(), &CHILD_PROCESS);
    let mut found: Vec<(Node, String, Fixes)> = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(method) = call.node("callee").and_then(|callee| method_of(env, callee, &bindings)) else {
            continue;
        };
        if !SYNC_METHODS.contains(&method.as_str()) {
            continue;
        }
        let options = options_argument(env, call, method == "execSync");
        if !lacks_deadline(env, call, options, &[]) {
            continue;
        }
        let edits: Vec<_> = process_timeout_fix(context, call, &method, timeout, options)
            .into_iter()
            .collect();
        let data = vec![("ms".to_string(), timeout.to_string())];
        let suggest = if edits.is_empty() {
            Vec::new()
        } else {
            vec![Suggestion {
                message_id: "addTimeout".into(),
                data: Some(data),
                edits,
            }]
        };
        found.push((
            call,
            method,
            Fixes {
                fix: Vec::new(),
                suggest,
            },
        ));
    }
    for (call, method, fixes) in found {
        let message = format!(
            "Give {method} a positive subprocess timeout, such as {{ timeout: 10_000 }}. A test runner timeout cannot interrupt a synchronous child process, so a stuck command can hang the suite. An exception fits only when this process must wait without a deadline."
        );
        context.report_fixing(RULE, (call.start(), Some(call.end())), message, &fixes);
    }
}
