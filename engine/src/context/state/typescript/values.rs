use super::Lower;
use crate::context::state::facts::{How, Origin, Value};
use crate::typescript::rules::support::view::Node;

const COMPARISONS: &[&str] = &["==", "!=", "===", "!==", "<", ">", "<=", ">="];

fn capital(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_uppercase())
}

pub(super) fn member_name(node: Node) -> Option<String> {
    let property = node.node("property").filter(|_| node.is("MemberExpression"))?;
    if node.flag("computed") {
        let text = property.text("value").filter(|_| property.is("Literal"));
        return text.map(|text| text.into_owned());
    }
    property.text("name").map(|name| name.into_owned())
}

impl Lower<'_> {
    pub(super) fn field_of(&self, node: Node) -> Option<(String, bool)> {
        if self.component {
            let name = node.text("name").filter(|_| node.is("Identifier"))?.into_owned();
            return (!self.local(&name) && self.fields.contains(&name)).then_some((name, false));
        }
        if let Some(other) = self.known.get(&node.index) {
            let name = member_name(node)?;
            return self.fields.contains(&name).then_some((name, *other));
        }
        let member = node.is("MemberExpression") && !node.flag("computed") && !self.foreign;
        let object = node.node("object").filter(|_| member)?;
        let property = node.node("property")?;
        let plain = property.text("name")?;
        let private = property.is("PrivateIdentifier");
        let name = if private {
            format!("#{plain}")
        } else {
            plain.into_owned()
        };
        let own = object.is("ThisExpression") || self.source(object) == self.owner;
        self.fields
            .contains(&name)
            .then_some((name, !own))
            .filter(|(_, other)| !other || private)
    }

    fn origin(&self, node: Node) -> Option<Origin> {
        if let Some((field, other)) = self.field_of(node) {
            return (!other).then_some(Origin::Field(field));
        }
        let name = node.text("name").filter(|_| node.is("Identifier"))?;
        let stable = self.local(&name) && !self.unstable.contains(name.as_ref());
        stable.then(|| Origin::Name(name.into_owned()))
    }

    fn derived(&self, node: Node, how: How) -> Option<Value> {
        self.origin(node).map(|from| Value::Derived { from, how })
    }

    fn call_value(&self, node: Node) -> Value {
        let callee = node.node("callee");
        let object = callee.and_then(|it| it.node("object"));
        let name = callee
            .and_then(|it| it.node("property").or(Some(it)))
            .and_then(|it| it.text("name"))
            .map(|it| it.into_owned())
            .unwrap_or_default();
        let arguments = node.nodes("arguments");
        let copy = match (object, arguments.as_slice()) {
            (Some(object), []) if name == "slice" => self.derived(object, How::Copy),
            (Some(object), []) => self.derived(object, How::Member(name.clone())),
            (Some(object), [only]) if name == "from" && self.source(object) == "Array" => {
                self.derived(*only, How::Copy)
            }
            _ => None,
        };
        copy.unwrap_or_else(|| {
            let arguments = arguments.iter().map(|argument| self.value(*argument)).collect();
            Value::Call { name, arguments }
        })
    }

    fn comparison(&self, node: Node) -> Value {
        let parts = (node.node("left"), node.node("right"), node.text("operator"));
        let (Some(left), Some(right), Some(operator)) = parts else {
            return Value::Opaque;
        };
        let known = matches!(
            self.value(right),
            Value::Null | Value::Literal { .. } | Value::Constant { .. }
        );
        let compared = (known && COMPARISONS.contains(&operator.as_ref()))
            .then(|| How::Compare(format!("{operator} {}", self.source(right))));
        compared
            .and_then(|how| self.derived(left, how))
            .unwrap_or(Value::Opaque)
    }

    fn member(&self, node: Node) -> Value {
        if self.field_of(node).is_some() {
            return self.derived(node, How::Same).unwrap_or(Value::Opaque);
        }
        let (Some(object), Some(property)) = (node.node("object"), node.node("property")) else {
            return Value::Opaque;
        };
        let name = property.text("name").unwrap_or_default();
        if node.flag("computed") {
            Value::Opaque
        } else if capital(self.source(object)) && capital(&name) {
            Value::Constant {
                text: self.source(node).to_string(),
            }
        } else {
            let how = match name.as_ref() {
                "length" | "size" => How::Length,
                _ => How::Member(name.to_string()),
            };
            self.derived(object, how).unwrap_or(Value::Opaque)
        }
    }

    pub(super) fn value(&self, node: Node) -> Value {
        let text = || self.source(node).to_string();
        match node.kind() {
            "Literal" => match text().as_str() {
                "true" => Value::True,
                "false" => Value::False,
                "null" => Value::Null,
                _ => Value::Literal { text: text() },
            },
            "TemplateLiteral" if node.nodes("expressions").is_empty() => Value::Literal { text: text() },
            "UnaryExpression" if text().starts_with('-') => Value::Literal { text: text() },
            "ArrayExpression" => {
                let elements = node.nodes("elements");
                let spread = elements
                    .first()
                    .filter(|it| elements.len() == 1 && it.is("SpreadElement"));
                let copied = spread
                    .and_then(|it| it.node("argument"))
                    .and_then(|it| self.derived(it, How::Copy));
                copied.unwrap_or(Value::Present)
            }
            "NewExpression" => {
                let first = node.nodes("arguments").first().copied();
                first
                    .and_then(|it| self.derived(it, How::Copy))
                    .unwrap_or(Value::Present)
            }
            "ObjectExpression" | "ArrowFunctionExpression" | "FunctionExpression" => Value::Present,
            "Identifier" if text() == "undefined" => Value::Null,
            "Identifier" => self.derived(node, How::Same).unwrap_or(Value::Opaque),
            "MemberExpression" => self.member(node),
            "BinaryExpression" => self.comparison(node),
            "CallExpression" => self.call_value(node),
            "ParenthesizedExpression" | "TSAsExpression" | "TSNonNullExpression" | "TSSatisfiesExpression" => {
                node.node("expression").map_or(Value::Opaque, |inner| self.value(inner))
            }
            _ => Value::Opaque,
        }
    }
}
