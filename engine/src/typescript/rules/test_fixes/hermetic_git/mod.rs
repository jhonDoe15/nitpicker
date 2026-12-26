//! `hermetic-git-in-tests`: a git process started from a test file without an `env` object that sets
//! `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_NOSYSTEM`, with the `env` option added where the options are a plain object.
mod fix;

use super::object_keys::collect_object_keys;
use crate::typescript::rules::Context;
use crate::typescript::rules::runtime::processes::bindings::subprocess_bindings;
use crate::typescript::rules::runtime::processes::timeouts::keys::property_key_name;
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::fixes::Fixes;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_runtime::per_test::subprocess::describe_subprocess;
use crate::typescript::rules::test_runtime::per_test::wrapper::describe_wrapper_call;

const RULE: &str = "hermetic-git-in-tests";
const MESSAGE: &str = "Run git in tests with a hermetic environment: pass an `env` object, written in this file, that sets GIT_CONFIG_GLOBAL (for example to '/dev/null') and GIT_CONFIG_NOSYSTEM=1, so the developer's global git config (commit signing, hooks) does not apply. Drop the inherited GIT_ variables as well, or a git hook's GIT_DIR redirects the command.";
const HERMETIC_KEYS: [&str; 2] = ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_NOSYSTEM"];

fn environment_node<'s>(scopes: &Scopes<'_, 's>, options: Option<Node<'s>>) -> Option<Node<'s>> {
    let resolved = resolve_constant(scopes, options).filter(|resolved| resolved.is("ObjectExpression"))?;
    let environment = resolved
        .nodes("properties")
        .into_iter()
        .find(|property| property.is("Property") && property_key_name(*property).as_deref() == Some("env"))?;
    environment.node("value")
}

fn is_hermetic<'s>(scopes: &Scopes<'_, 's>, options: Option<Node<'s>>) -> bool {
    let (found, _) = collect_object_keys(scopes, environment_node(scopes, options), property_key_name);
    HERMETIC_KEYS.iter().all(|key| found.contains(*key))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let bindings = subprocess_bindings(view.program());
    let mut reported: Vec<Node> = Vec::new();
    let mut found: Vec<(Node, Fixes)> = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let candidate = match describe_subprocess(scopes, call, &bindings) {
            Some(direct) => Some((direct.command, direct.options_node, call)),
            None => describe_wrapper_call(scopes, call, &bindings)
                .filter(|wrapped| {
                    wrapped.inner.command.as_deref() != Some("git") && wrapped.command.as_deref() == Some("git")
                })
                .map(|wrapped| (Some("git".to_string()), wrapped.inner.options_node, wrapped.node)),
        };
        let Some((command, options, node)) = candidate else {
            continue;
        };
        if command.as_deref() != Some("git") || reported.contains(&node) || is_hermetic(scopes, options) {
            continue;
        }
        reported.push(node);
        found.push((
            node,
            Fixes::fix(fix::hermetic_fix(context, options).into_iter().collect()),
        ));
    }
    for (node, fixes) in found {
        context.report_fixing(RULE, (node.start(), Some(node.end())), MESSAGE.to_string(), &fixes);
    }
}
