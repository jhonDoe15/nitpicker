//! `TSNonNullExpression.js` of jsx-ast-utils-x 0.1.0: the text of a member chain that holds a `!`, built from names
//! and literals without the reading of the other extractors (an `undefined` name stays a name, a literal keeps its own
//! value).
use super::extract::{call, raw_literal, text_of};
use super::value::{Got, Unsure, V};
use crate::typescript::rules::support::view::Node;

const MAX_DEPTH: usize = 200;

fn navigate(object: &V, property: &V, member: Node) -> String {
    let (object, property) = (object.string(), property.string());
    match (member.flag("computed"), member.flag("optional")) {
        (true, true) => format!("{object}?.[{property}]"),
        (true, false) => format!("{object}[{property}]"),
        (false, true) => format!("{object}?.{property}"),
        (false, false) => format!("{object}.{property}"),
    }
}

fn part(node: Option<Node>, depth: usize) -> Got {
    node.map_or(Err(Unsure), |node| value(node, depth + 1))
}

pub fn value(node: Node, depth: usize) -> Got {
    if depth > MAX_DEPTH {
        return Err(Unsure);
    }
    match node.kind() {
        "Identifier" => return Ok(V::Str(text_of(node, "name")?)),
        "Literal" => return raw_literal(node),
        "TSAsExpression" => return part(node.node("expression"), depth),
        "CallExpression" => return call(node, depth),
        "ThisExpression" => return Ok(V::text("this")),
        "TSNonNullExpression" => return Ok(V::Str(format!("{}!", part(node.node("expression"), depth)?.string()))),
        "MemberExpression" => {
            let object = part(node.node("object"), depth)?;
            let property = part(node.node("property"), depth)?;
            return Ok(V::Str(navigate(&object, &property, node)));
        }
        _ => {}
    }
    let mut inner = node.node("expression");
    while let Some(expression) = inner {
        if expression.is("Identifier") {
            return Ok(V::Str(text_of(expression, "name")?));
        }
        inner = expression.node("expression");
    }
    Ok(V::text(""))
}
