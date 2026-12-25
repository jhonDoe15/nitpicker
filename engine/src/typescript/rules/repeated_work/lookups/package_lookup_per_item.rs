//! `no-package-lookup-per-item`: an installed package or module file looked up again for every item, with inputs that
//! do not change. Ported from `no-package-lookup-per-item.mts`.
use super::package_lookups::{is_package_lookup, lookup_inputs};
use crate::typescript::rules::Context;
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::repeated_runs::invariance::invariant_in;
use crate::typescript::rules::repeated_runs::{is_function, some_node};
use crate::typescript::rules::repeated_work::{reads_memo, text_of};
use crate::typescript::rules::runtime::child_heaps::repeated_starts::starts_repeatedly;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-package-lookup-per-item";

fn remembers(scopes: &Scopes, function: Node) -> bool {
    let Some(body) = function.node("body") else {
        return false;
    };
    reads_memo(body, &mut |_| true)
        || some_node(body, &mut |node| {
            if !node.is("AssignmentExpression") {
                return false;
            }
            let variable = node
                .node("left")
                .filter(|left| left.is("Identifier"))
                .and_then(|left| variable_of(scopes, left));
            variable.is_some_and(|variable| {
                !scopes
                    .defs(variable)
                    .iter()
                    .any(|definition| function.contains(definition.name))
            })
        })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let env = Env {
        scopes,
        source: context.file.text,
    };
    let text = context.file.text;
    let mut found = Vec::new();
    for node in view
        .nodes()
        .filter(|node| node.is("CallExpression") && is_package_lookup(*node))
    {
        let function = node.ancestors().find(|ancestor| is_function(*ancestor));
        let boundary = function.unwrap_or(node);
        if !lookup_inputs(node)
            .into_iter()
            .all(|input| invariant_in(scopes, input, boundary))
            || !starts_repeatedly(env, node)
            || function.is_some_and(|function| remembers(scopes, function))
        {
            continue;
        }
        let callee = node.node("callee").map_or("", |callee| text_of(text, callee));
        let message = format!(
            "`{callee}` runs again for every item, with the same inputs. Look it up once (per process or per folder) and keep the result."
        );
        found.push((node, message));
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
