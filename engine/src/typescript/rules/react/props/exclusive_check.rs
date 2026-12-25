//! `no-runtime-exclusive-props-check`: an `if` that rejects a combination of props at runtime.
use super::components::components;
use crate::typescript::rules::Context;
use crate::typescript::rules::react::name_of;
use crate::typescript::rules::support::view::{Node, Value};
use std::borrow::Cow;

const RULE: &str = "no-runtime-exclusive-props-check";

struct Presence {
    prop: String,
    present: bool,
}

/// `staticKeyName` of a destructured property.
fn static_key(owner: Node) -> Option<String> {
    if owner.flag("computed") {
        return None;
    }
    let key = owner.node("key")?;
    if key.is("Identifier") {
        return name_of(Some(key));
    }
    if !key.is("Literal") {
        return None;
    }
    let text = key.get("value");
    matches!(text, Value::Text(..))
        .then(|| key.view.text(text).map(Cow::into_owned))
        .flatten()
}

fn local_name(property: Node) -> Option<String> {
    let value = property.node("value")?;
    let target = if value.is("AssignmentPattern") {
        value.node("left")?
    } else {
        value
    };
    if target.is("Identifier") {
        name_of(Some(target))
    } else {
        None
    }
}

/// `propResolver`: the prop a node reads from the first parameter.
fn prop_resolver<'a, 's: 'a>(parameter: Option<Node<'s>>) -> Box<dyn Fn(Node<'s>) -> Option<String> + 'a> {
    match parameter {
        Some(pattern) if pattern.is("ObjectPattern") => {
            let mut locals: Vec<(Option<String>, Option<String>)> = Vec::new();
            for property in pattern
                .nodes("properties")
                .into_iter()
                .filter(|each| each.is("Property"))
            {
                locals.push((local_name(property), static_key(property)));
            }
            Box::new(move |node| {
                if !node.is("Identifier") {
                    return None;
                }
                let name = name_of(Some(node))?;
                locals
                    .iter()
                    .rev()
                    .find(|(local, _)| local.as_deref() == Some(name.as_str()))
                    .and_then(|(_, key)| key.clone())
            })
        }
        Some(identifier) if identifier.is("Identifier") => {
            let parameter = name_of(Some(identifier));
            Box::new(move |node| {
                let object = node
                    .node("object")
                    .filter(|_| node.is("MemberExpression") && !node.flag("computed"))?;
                if !object.is("Identifier") || name_of(Some(object)) != parameter {
                    return None;
                }
                name_of(node.node("property"))
            })
        }
        _ => Box::new(|_| None),
    }
}

fn is_absent_value(node: Node) -> bool {
    (node.is("Identifier") && name_of(Some(node)).as_deref() == Some("undefined"))
        || (node.is("Literal") && node.text("raw").as_deref() == Some("null"))
}

fn comparison_presence<'s>(node: Node<'s>, prop_of: &dyn Fn(Node<'s>) -> Option<String>) -> Option<Presence> {
    let operator = node.text("operator")?;
    let present = operator == "!==" || operator == "!=";
    let absent = operator == "===" || operator == "==";
    let (left, right) = (node.node("left")?, node.node("right")?);
    let left_prop = prop_of(left);
    let other = if left_prop.is_none() { left } else { right };
    let prop = left_prop.or_else(|| prop_of(right))?;
    ((present || absent) && is_absent_value(other)).then_some(Presence { prop, present })
}

fn presence_of<'s>(node: Node<'s>, prop_of: &dyn Fn(Node<'s>) -> Option<String>) -> Option<Presence> {
    if let Some(prop) = prop_of(node) {
        return Some(Presence { prop, present: true });
    }
    if node.is("UnaryExpression") && node.text("operator").as_deref() == Some("!") {
        return prop_of(node.node("argument")?).map(|prop| Presence { prop, present: false });
    }
    if node.is("BinaryExpression") {
        comparison_presence(node, prop_of)
    } else {
        None
    }
}

/// `logicalOperands`: the operands of a chain of one logical operator, ordered by position.
fn logical_operands(test: Node) -> Vec<Node> {
    let mut operands = Vec::new();
    let mut pending = vec![test];
    let mut at = 0;
    while at < pending.len() {
        let node = pending[at];
        at += 1;
        if node.is("LogicalExpression") && node.text("operator").as_deref() == Some("&&") {
            pending.extend(node.node("left"));
            pending.extend(node.node("right"));
        } else {
            operands.push(node);
        }
    }
    operands.sort_by_key(Node::start);
    operands
}

fn exclusive_props<'s>(test: Node<'s>, prop_of: &dyn Fn(Node<'s>) -> Option<String>) -> Vec<String> {
    let checks: Vec<Option<Presence>> = logical_operands(test)
        .into_iter()
        .map(|operand| presence_of(operand, prop_of))
        .collect();
    let presences: Vec<&Presence> = checks.iter().flatten().collect();
    if presences.len() < checks.len() {
        return Vec::new();
    }
    let mut props: Vec<String> = presences.iter().map(|each| each.prop.clone()).collect();
    props.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    props.dedup();
    let same_kind = presences.iter().all(|each| each.present == presences[0].present);
    if same_kind && props.len() >= 2 {
        props
    } else {
        Vec::new()
    }
}

fn rejects(statement: Node) -> bool {
    if statement.is("ThrowStatement") {
        return true;
    }
    let Some(call) = statement
        .node("expression")
        .filter(|call| statement.is("ExpressionStatement") && call.is("CallExpression"))
    else {
        return false;
    };
    let Some(callee) = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    let on_console = callee
        .node("object")
        .is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("console"));
    let method = callee
        .node("property")
        .filter(|property| property.is("Identifier"))
        .and_then(|property| name_of(Some(property)));
    on_console && matches!(method.as_deref(), Some("error" | "warn"))
}

fn consequent_rejects(consequent: Node) -> bool {
    if consequent.is("BlockStatement") {
        consequent.nodes("body").into_iter().any(rejects)
    } else {
        rejects(consequent)
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    for component in components(view.nodes()) {
        let prop_of = prop_resolver(component.function.list("params").first().copied().flatten());
        for statement in component.ifs {
            let Some(test) = statement.node("test") else { continue };
            let props = exclusive_props(test, &*prop_of);
            let Some(consequent) = statement.node("consequent") else {
                continue;
            };
            if !props.is_empty() && consequent_rejects(consequent) {
                let listed: Vec<String> = props.iter().map(|prop| format!("`{prop}`")).collect();
                let message = format!(
                    "Props {} are checked together at runtime. Make the props a discriminated union \
                     (`{{ icon: Icon; image?: never }} | {{ image: string; icon?: never }}`) so the compiler rejects \
                     the combination.",
                    listed.join(", ")
                );
                context.report_range(RULE, statement.start(), Some(statement.end()), message);
            }
        }
    }
}
