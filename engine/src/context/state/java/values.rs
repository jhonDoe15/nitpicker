use super::Lower;
use crate::context::state::facts::{How, Origin, Value};
use crate::engine::source::named_children;
use tree_sitter::Node;

const COPIES: &[&str] = &[
    "List",
    "Set",
    "Map",
    "ArrayList",
    "HashSet",
    "HashMap",
    "LinkedList",
    "ImmutableList",
];
const COMPARISONS: &[&str] = &["==", "!=", "<", ">", "<=", ">="];

fn constant(name: &str) -> bool {
    name.len() > 1
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

pub(super) fn capital(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

impl Lower<'_> {
    pub(super) fn field_of<'t>(&self, node: Node<'t>) -> Option<(String, Option<Node<'t>>)> {
        match node.kind() {
            "identifier" => {
                let name = self.text(node);
                let inherited = self.known(node) == Some(true);
                let bare = inherited || (!self.foreign && self.local(name).is_none() && self.fields.contains(name));
                bare.then(|| (name.to_string(), None))
            }
            "field_access" => {
                let name = self.text(node.child_by_field_name("field")?);
                let object = node.child_by_field_name("object")?;
                self.fields.contains(name).then(|| (name.to_string(), Some(object)))
            }
            _ => None,
        }
    }

    pub(super) fn own_object(&self, object: Option<Node>) -> bool {
        object.is_none_or(|object| {
            let text = self.text(object);
            text == self.owner
                || text.ends_with(&format!("{}.this", self.owner))
                || (!self.foreign && object.kind() == "this")
        }) && (!self.foreign || object.is_some())
    }

    pub(super) fn own_access(&self, node: Node, object: Option<Node>) -> bool {
        self.own_object(object) || (object.is_none() && self.known(node) == Some(true))
    }

    fn origin(&self, node: Node) -> Option<Origin> {
        if let Some((field, object)) = self.field_of(node) {
            return self.own_access(node, object).then_some(Origin::Field(field));
        }
        let name = self.text(node);
        let stable = node.kind() == "identifier" && self.local(name).is_some() && !self.unstable.contains(name);
        stable.then(|| Origin::Name(name.to_string()))
    }

    fn derived(&self, node: Node, how: How) -> Option<Value> {
        self.origin(node).map(|from| Value::Derived { from, how })
    }

    fn call_value(&self, node: Node) -> Value {
        let name = node.child_by_field_name("name").map_or("", |it| self.text(it));
        let object = node.child_by_field_name("object");
        let arguments = node
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default();
        let read = match (object, arguments.as_slice()) {
            (Some(object), []) => {
                let how = match name {
                    "size" | "length" => How::Length,
                    "isEmpty" => How::Empty,
                    _ => How::Member(name.to_string()),
                };
                self.derived(object, how)
            }
            (Some(object), [only]) if name == "copyOf" && COPIES.contains(&self.text(object)) => {
                self.derived(*only, How::Copy)
            }
            _ => None,
        };
        read.unwrap_or_else(|| {
            let arguments = arguments.iter().map(|argument| self.value(*argument)).collect();
            Value::Call {
                name: name.to_string(),
                arguments,
            }
        })
    }

    fn comparison(&self, node: Node) -> Value {
        let parts = ["left", "right", "operator"].map(|field| node.child_by_field_name(field));
        let [Some(left), Some(right), Some(operator)] = parts else {
            return Value::Opaque;
        };
        let operator = self.text(operator);
        let against = match self.value(right) {
            Value::Null | Value::Literal { .. } | Value::Constant { .. } => self.text(right),
            _ => return Value::Opaque,
        };
        let compared = COMPARISONS
            .contains(&operator)
            .then(|| How::Compare(format!("{operator} {against}")));
        compared
            .and_then(|how| self.derived(left, how))
            .unwrap_or(Value::Opaque)
    }

    pub(super) fn value(&self, node: Node) -> Value {
        let literal = || Value::Literal {
            text: self.text(node).to_string(),
        };
        match node.kind() {
            "true" => Value::True,
            "false" => Value::False,
            "null_literal" => Value::Null,
            "string_literal" | "character_literal" => literal(),
            kind if kind.ends_with("_literal") => literal(),
            "unary_expression" if self.text(node).starts_with('-') => literal(),
            "object_creation_expression" => {
                let arguments = node
                    .child_by_field_name("arguments")
                    .map(named_children)
                    .unwrap_or_default();
                let kind = node.child_by_field_name("type").map_or("", |it| self.text(it));
                let copy = COPIES.contains(&kind.split('<').next().unwrap_or(kind));
                let copied = arguments
                    .first()
                    .filter(|_| copy)
                    .and_then(|first| self.derived(*first, How::Copy));
                copied.unwrap_or(Value::Present)
            }
            "array_creation_expression" | "array_initializer" | "lambda_expression" => Value::Present,
            "parenthesized_expression" => node.named_child(0).map_or(Value::Opaque, |inner| self.value(inner)),
            "binary_expression" => self.comparison(node),
            "method_invocation" => self.call_value(node),
            "field_access" => {
                let name = node.child_by_field_name("field").map_or("", |it| self.text(it));
                let object = node.child_by_field_name("object");
                if self
                    .field_of(node)
                    .is_some_and(|(_, object)| self.own_access(node, object))
                {
                    self.derived(node, How::Same).unwrap_or(Value::Opaque)
                } else if constant(name) || (capital(name) && object.is_some_and(|it| capital(self.text(it)))) {
                    Value::Constant {
                        text: self.text(node).to_string(),
                    }
                } else {
                    let how = if name == "length" {
                        How::Length
                    } else {
                        How::Member(name.to_string())
                    };
                    object
                        .and_then(|object| self.derived(object, how))
                        .unwrap_or(Value::Opaque)
                }
            }
            "identifier" => self.derived(node, How::Same).unwrap_or_else(|| {
                let name = self.text(node);
                if constant(name) {
                    Value::Constant { text: name.to_string() }
                } else {
                    Value::Opaque
                }
            }),
            _ => Value::Opaque,
        }
    }
}
