//! `react-no-hydration-mismatch`: rendered output that branches on a browser-only value in a server-rendered app.
use super::browser_hooks::Hooks;
use super::browser_tests::Browser;
use super::initial_state::{browser_initial_value, in_component_render, suppressed};
use crate::typescript::rules::react::{name_of, own_nodes};
use crate::typescript::rules::escaping::is_valid_regex;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::Context;

const RULE: &str = "react-no-hydration-mismatch";
const SERVER_RENDERED: &str = "server-rendered";
const MISMATCH: &str = concat!(
    "This renders different markup on the server, where `window`, `document` and `navigator` do not exist, ",
    "than in the first client render, so React reports a hydration mismatch and renders this part again on ",
    "the client. Render the same output on both and switch after mounting: read the browser value with ",
    "`useSyncExternalStore(subscribe, getSnapshot, () => serverValue)`, or set it in an effect. ",
    "An exception fits only when this component never renders on the server (loaded with `ssr: false`)."
);

fn initial_message(name: &str) -> String {
    format!(
        "The initial value of `{name}` reads a browser-only value while rendering and `{name}` is rendered, so the \
         server renders it with one value and the first client render with another. React reports a hydration \
         mismatch and renders this part again on the client. Start with the value the server has and set the \
         browser value in an effect, or read it with `useSyncExternalStore(subscribe, getSnapshot, () => serverValue)`. \
         An exception fits only when this component never renders on the server (loaded with `ssr: false`)."
    )
}

/// `branchTest`: the test and the rendered branches of a conditional or an `&&`.
fn branch_test(node: Node) -> Option<(Node, Vec<Node>)> {
    if node.is("ConditionalExpression") {
        return Some((node.node("test")?, vec![node.node("consequent")?, node.node("alternate")?]));
    }
    let and = node.is("LogicalExpression") && node.text("operator").as_deref() == Some("&&");
    if and { Some((node.node("left")?, vec![node.node("right")?])) } else { None }
}

/// A regular expression literal whose value typescript-estree leaves `null` because it cannot be built.
fn unbuildable_regex(literal: Node) -> bool {
    let Value::Node(at) = literal.get("regex") else { return false };
    let regex = literal.view.at(at);
    !is_valid_regex(&regex.text("pattern").unwrap_or_default(), &regex.text("flags").unwrap_or_default())
}

fn renders_nothing(branches: &[Node]) -> bool {
    branches.iter().all(|branch| match branch.kind() {
        "Literal" => matches!(branch.text("raw").as_deref(), Some("null" | "false")) || unbuildable_regex(*branch),
        "Identifier" => name_of(Some(*branch)).as_deref() == Some("undefined"),
        _ => false,
    })
}

fn renders_portal(branches: &[Node]) -> bool {
    branches.iter().any(|branch| {
        own_nodes(*branch).into_iter().any(|node| {
            let callee = node.node("callee").filter(|_| node.is("CallExpression"));
            let name = callee.and_then(|callee| match callee.kind() {
                "Identifier" => name_of(Some(callee)),
                "MemberExpression" if !callee.flag("computed") => name_of(callee.node("property")),
                _ => None,
            });
            name.as_deref() == Some("createPortal")
        })
    })
}

fn rendered_position(node: Node) -> bool {
    let Some(parent) = node.parent() else { return false };
    if parent.is("JSXExpressionContainer") {
        return parent.parent().is_some_and(|holder| holder.is("JSXElement") || holder.is("JSXFragment"));
    }
    parent.is("ReturnStatement") || (parent.is("ArrowFunctionExpression") && parent.node("body") == Some(node))
}

fn inside_other_branch(node: Node) -> bool {
    node.ancestors().any(|ancestor| {
        ancestor.is("JSXExpressionContainer")
            && ancestor.node("expression").is_some_and(|expression| expression != node && branch_test(expression).is_some())
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let browser = Browser { scopes, path: context.file.path, program: context.file.program, hooks: Hooks::default() };
    let mut found: Vec<(Node, String)> = Vec::new();
    for node in view.nodes() {
        match node.kind() {
            "CallExpression" => {
                if let Some(initial) = browser_initial_value(&browser, node) {
                    found.push((initial.initializer, initial_message(&initial.name)));
                }
            }
            "ConditionalExpression" | "LogicalExpression" => {
                let Some((test, branches)) = branch_test(node) else { continue };
                let flagged = rendered_position(node)
                    && in_component_render(node)
                    && browser.tests_browser(test)
                    && !(renders_nothing(&branches) || renders_portal(&branches))
                    && !inside_other_branch(node)
                    && !suppressed(node);
                if flagged {
                    found.push((test, MISMATCH.to_string()));
                }
            }
            _ => {}
        }
    }
    for (node, message) in found {
        let conditions = vec![(SERVER_RENDERED.to_string(), String::new())];
        context.report_when(RULE, node.start(), Some(node.end()), message, conditions);
    }
}
