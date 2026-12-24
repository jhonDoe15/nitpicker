//! `no-moving-image-in-tests`: a Testcontainers container started from an image name with no tag or with `latest`.
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-moving-image-in-tests";
const MESSAGE: &str = "This test starts a container image with no fixed version: the name has no tag or ends in :latest, so the registry decides which version runs, and the same commit starts passing or failing when a new one is published. Name the version you test against, such as postgres:17.2, or pin the digest.";

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    if !context.file.text.contains("testcontainers") {
        return;
    }
    let found: Vec<(u32, u32)> = view
        .nodes()
        .filter_map(|node| image_argument(scopes, node))
        .filter(|argument| literal_of(scopes, *argument).is_some_and(|name| moves(&name)))
        .map(|argument| (argument.start(), argument.end()))
        .collect();
    for (start, end) in found {
        context.report_range(RULE, start, Some(end), MESSAGE.to_string());
    }
}

fn image_argument<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Node<'s>> {
    let constructed = if node.is("NewExpression") {
        node.node("callee")?
    } else if node.is("CallExpression") && node.node("callee")?.is("Super") {
        std::iter::successors(node.parent(), |parent| parent.parent())
            .find(|parent| parent.is("ClassDeclaration") || parent.is("ClassExpression"))?
            .node("superClass")?
    } else {
        return None;
    };
    let arguments = node.list("arguments");
    let [Some(argument)] = arguments[..] else { return None };
    is_container(scopes, constructed).then_some(argument)
}

fn is_container<'s>(scopes: &Scopes<'_, 's>, callee: Node<'s>) -> bool {
    if !callee.is("Identifier") {
        return false;
    }
    let Some(definition) = defs(scopes, callee).into_iter().next() else { return false };
    if definition.kind != DefKind::ImportBinding {
        return false;
    }
    let source = definition
        .node
        .parent()
        .and_then(|declaration| declaration.node("source"))
        .and_then(|source| source.text("value"));
    let from_library =
        source.is_some_and(|source| source == "testcontainers" || source.starts_with("@testcontainers/"));
    let imported = definition.node.node("imported").and_then(|imported| imported.name());
    from_library && imported.is_some_and(|name| name.ends_with("Container"))
}

fn literal_of<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<String> {
    if node.is("Literal") && matches!(node.get("value"), Value::Text(..)) {
        return node.text("value").map(|text| text.into_owned());
    }
    if node.is("TemplateLiteral") {
        let quasis = node.nodes("quasis");
        let quasis = node.nodes("quasis");
        let [quasi] = quasis[..] else { return None };
        let Value::Node(index) = quasi.get("value") else { return None };
        return quasi.view.at(index).text("cooked").map(|text| text.into_owned());
    }
    if !node.is("Identifier") {
        return None;
    }
    let definition = defs(scopes, node).into_iter().next()?;
    let constant = definition.kind == DefKind::Variable
        && definition.node.parent().and_then(|declaration| declaration.text("kind")).as_deref() == Some("const")
        && definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    let initial = definition.node.node("init").filter(|init| constant && !init.is("Identifier"))?;
    literal_of(scopes, initial)
}

/// A name with no tag or with `latest`; a digest and a local build are fixed, and a bare version is no name.
fn moves(name: &str) -> bool {
    static UNTAGGED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^([a-zA-Z0-9.-]+(:[0-9]+)?/)?([a-z0-9._-]+/)*[a-z][a-z0-9._-]*$").expect("regex")
    });
    !name.contains('@') && !name.starts_with("localhost/") && (name.ends_with(":latest") || UNTAGGED.is_match(name))
}
