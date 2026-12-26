//! `literalValue` (`fixes/reuse/literal-values.mts`): the value of an expression made of literals only.
use crate::typescript::rules::patterns::syntax::string_value;
use crate::typescript::rules::support::fixes::edits::key_name;
use crate::typescript::rules::support::view::{Node, Value};

const MAX_DEPTH: usize = 8;

pub type Field = (String, Literal);

#[derive(Debug, PartialEq)]
pub enum Literal {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<Literal>),
    Object(Vec<Field>),
}

impl Literal {
    pub fn text(&self) -> Option<&str> {
        match self {
            Literal::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn fields(&self) -> Option<&[Field]> {
        match self {
            Literal::Object(fields) => Some(fields),
            _ => None,
        }
    }
}

fn number_of(node: Node) -> Option<Literal> {
    let argument = node.node("argument").filter(|argument| argument.is("Literal"))?;
    let Value::Number(number) = argument.get("value") else {
        return None;
    };
    match node.text("operator").as_deref() {
        Some("-") => Some(Literal::Number(-number)),
        Some("+") => Some(Literal::Number(number)),
        _ => None,
    }
}

fn plain_literal(node: Node) -> Option<Literal> {
    if node.has("regex") || node.has("bigint") {
        return None;
    }
    match node.get("value") {
        Value::Null => Some(Literal::Null),
        Value::Bool(value) => Some(Literal::Bool(value)),
        Value::Number(number) => Some(Literal::Number(number)),
        _ => string_value(Some(node)).map(Literal::Text),
    }
}

fn field_of(property: Node, depth: usize) -> Option<Field> {
    let plain = property.is("Property")
        && !property.flag("computed")
        && !property.flag("method")
        && property.text("kind").as_deref() == Some("init");
    let key = property.node("key").filter(|_| plain)?;
    let name = if key.is("Identifier") {
        key_name(property)
    } else {
        string_value(Some(key))
    }?;
    let value = value_at(property.node("value")?, depth)?;
    (name != "__proto__").then_some((name, value))
}

fn value_at(node: Node, depth: usize) -> Option<Literal> {
    let below = depth.checked_sub(1)?;
    match node.kind() {
        "TSAsExpression" | "TSSatisfiesExpression" => value_at(node.node("expression")?, below),
        "ArrayExpression" => node
            .list("elements")
            .into_iter()
            .map(|element| value_at(element?, below))
            .collect::<Option<Vec<_>>>()
            .map(Literal::List),
        "ObjectExpression" => node
            .nodes("properties")
            .into_iter()
            .map(|property| field_of(property, below))
            .collect::<Option<Vec<_>>>()
            .map(Literal::Object),
        "Literal" => plain_literal(node),
        "TemplateLiteral" => string_value(Some(node)).map(Literal::Text),
        "UnaryExpression" => number_of(node),
        _ => None,
    }
}

pub fn literal_value(node: Node) -> Option<Literal> {
    value_at(node, MAX_DEPTH)
}
