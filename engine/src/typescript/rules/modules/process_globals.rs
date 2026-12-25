//! `no-process-globals-outside-main-guard`: `process.argv`, `process.exit` and `process.exitCode` outside an
//! `if (import.meta.main)` or `if (require.main === module)` guard, so tests can import the script's function.
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::is_identifier;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-process-globals-outside-main-guard";
const MEMBERS: [&str; 3] = ["argv", "exit", "exitCode"];

pub(crate) fn is_entry_point(node: Node) -> bool {
    node.is("MetaProperty")
        || (node.is("MemberExpression")
            && is_identifier(node.node("object"), "require")
            && is_identifier(node.node("property"), "main"))
}

/// `mentionsEntryPoint`: the node or anything under it is `import.meta` or `require.main`.
pub(crate) fn mentions_entry_point(node: Node) -> bool {
    node.descendants().into_iter().any(is_entry_point)
}

/// An ancestor `if` whose test mentions an entry point and whose test or consequent holds the node.
fn inside_main_guard(node: Node) -> bool {
    node.ancestors()
        .filter(|ancestor| ancestor.is("IfStatement"))
        .any(|guard| {
            let Some(test) = guard.node("test") else { return false };
            let held = test.contains(node)
                || guard
                    .node("consequent")
                    .is_some_and(|consequent| consequent.contains(node));
            held && mentions_entry_point(test)
        })
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let mut found = Vec::new();
    for node in view
        .nodes()
        .filter(|node| node.is("MemberExpression") && !node.flag("computed"))
    {
        let member = node
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name());
        let Some(member) = member.filter(|member| MEMBERS.contains(&member.as_ref())) else {
            continue;
        };
        if is_identifier(node.node("object"), "process") && !inside_main_guard(node) {
            found.push((node.start(), node.end(), member.into_owned()));
        }
    }
    for (start, end, member) in found {
        let message = format!(
            "A test helper or fixture script may use process.{member} only inside a main guard such as `if (import.meta.main)`. Export a function that takes the arguments and returns the exit code, and call it from the main guard, so tests can import it instead of spawning it."
        );
        context.report_range(RULE, start, Some(end), message);
    }
}
