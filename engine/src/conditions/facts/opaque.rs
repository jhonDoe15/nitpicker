//! The comparisons of Java and Kotlin whose answer the values of their sides do not give: two references, a number
//! that a `float` rounds, or a number against a value of another type.
use crate::conditions::node::Node;
use crate::conditions::reading::types::{Types, without_mark};
use crate::near::findings::literals::js_parse;

#[derive(Clone, Copy)]
pub struct References<'s> {
    pub types: &'s Types,
    pub kotlin: bool,
}

const PRIMITIVES: [&str; 8] = ["int", "long", "short", "byte", "char", "boolean", "float", "double"];
const BOXES: [&str; 7] = ["Int", "Long", "Short", "Byte", "Char", "Double", "Float"];
const ARITHMETIC: [&str; 10] = ["-", "*", "/", "%", "<<", ">>", ">>>", "&", "|", "^"];
const RELATIONS: [&str; 8] = ["==", "!=", "===", "!==", "<", "<=", ">", ">="];

impl<'s> References<'s> {
    fn type_of(self, node: &Node) -> Option<&'s str> {
        let name = node.value.as_ref().filter(|_| node.is("name"))?;
        self.types.get(name).map(|text| without_mark(text))
    }
}

fn is_singleton(node: &Node) -> bool {
    matches!(node.literal, Some("null" | "enum"))
}

fn is_primitive(node: &Node, references: References) -> bool {
    (node.is("literal") && matches!(node.literal, Some("number" | "char" | "boolean" | "null")))
        || references.type_of(node).is_some_and(|of| PRIMITIVES.contains(&of))
        || (node.is("binary") && node.value_in(&ARITHMETIC))
}

fn is_identity_test(node: &Node, references: References) -> bool {
    if references.kotlin {
        return node.value_is("===") && !node.children.iter().any(|side| is_singleton(side));
    }
    node.value_in(&["==", "!="])
        && !node
            .children
            .iter()
            .any(|side| is_primitive(side, references) || is_singleton(side))
}

/// The number literal of a comparison and the type of its other side.
fn number_test<'n>(node: &'n Node, references: References<'n>) -> Option<(&'n Node, &'n str)> {
    let (left, right) = (node.child(0), node.child(1));
    let (literal, other) = if left.is_literal("number") {
        (left, right)
    } else {
        (right, left)
    };
    literal
        .is_literal("number")
        .then(|| Some((&**literal, references.type_of(other)?)))
        .flatten()
}

fn is_rounded(literal: &Node) -> bool {
    let text = literal.value.as_deref().expect("condition tree: a number has a value");
    let value = js_parse(text.strip_suffix(['l', 'L', 'f', 'F', 'd', 'D']).unwrap_or(text));
    value.is_finite() && f64::from(value as f32) != value
}

pub fn is_opaque(node: &Node, references: References) -> bool {
    if !node.is("binary") || !node.value_in(&RELATIONS) || node.equal {
        return false;
    }
    if is_identity_test(node, references) {
        return true;
    }
    let Some((literal, of)) = number_test(node, references) else {
        return false;
    };
    let is_float = matches!(of, "float" | "Float");
    let is_untyped = references.kotlin
        && node.value.as_ref().is_some_and(|operator| operator.len() == 2)
        && !PRIMITIVES.contains(&of)
        && !BOXES.contains(&of);
    (is_float && is_rounded(literal)) || is_untyped
}
