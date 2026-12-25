use super::super::catches::handling::pattern_names;
use super::super::catches::shapes::unwrap;
use super::logs::SHAPE_MEMBERS;
use super::names::{last_name, member_name};
use crate::typescript::rules::support::nodes::TYPE_WRAPPERS;
use crate::typescript::rules::support::view::{Node, Value};

pub fn tells_apart(test: Node, helper: Node) -> bool {
    let taken = taken_names(helper);
    test.descendants().into_iter().any(|node| {
        let classed = node.is("BinaryExpression")
            && node.text("operator").as_deref() == Some("instanceof")
            && node.node("right").and_then(last_name).as_deref() != Some("Error");
        classed || (reads(node, &taken) && !asks_only_its_shape(node, test))
    })
}

fn taken_names(helper: Node) -> Vec<String> {
    let mut taken: Vec<String> = helper
        .nodes("params")
        .into_iter()
        .flat_map(|param| pattern_names(Some(param)))
        .collect();
    for declarator in helper
        .descendants()
        .into_iter()
        .filter(|node| node.is("VariableDeclarator"))
    {
        let from_given = declarator
            .node("init")
            .is_some_and(|init| init.descendants().into_iter().any(|node| reads(node, &taken)));
        if from_given {
            taken.extend(pattern_names(declarator.node("id")));
        }
    }
    taken
}

fn reads(node: Node, taken: &[String]) -> bool {
    let property = node.parent().is_some_and(|parent| {
        parent.is("MemberExpression") && !parent.flag("computed") && parent.node("property") == Some(node)
    });
    node.is("Identifier")
        && !property
        && node
            .name()
            .is_some_and(|name| taken.iter().any(|known| known.as_str() == name))
}

fn asks_only_its_shape<'s>(value: Node<'s>, test: Node<'s>) -> bool {
    let mut node = value;
    while node != test {
        let Some(parent) = node.parent() else { return false };
        match parent.kind() {
            "MemberExpression" => {
                return member_name(parent).is_some_and(|name| SHAPE_MEMBERS.contains(&name.as_str()));
            }
            "BinaryExpression" => return compares_shape(parent),
            "UnaryExpression" if parent.text("operator").as_deref() == Some("typeof") => return true,
            "UnaryExpression" | "LogicalExpression" => {}
            kind if TYPE_WRAPPERS.contains(&kind) => {}
            _ => return false,
        }
        node = parent;
    }
    true
}

fn compares_shape(comparison: Node) -> bool {
    let operator = comparison.text("operator").unwrap_or_default();
    let sides = [comparison.node("left"), comparison.node("right")].map(|side| side.map(unwrap));
    match operator.as_ref() {
        "instanceof" => true,
        "in" => sides[0]
            .and_then(|left| left.text("value"))
            .is_some_and(|key| SHAPE_MEMBERS.contains(&key.as_ref())),
        "===" | "!==" | "==" | "!=" => sides.into_iter().flatten().any(|side| {
            let null = side.is("Literal") && side.get("value") == Value::Null;
            null || (side.is("Identifier") && side.name().as_deref() == Some("undefined"))
        }),
        _ => false,
    }
}
