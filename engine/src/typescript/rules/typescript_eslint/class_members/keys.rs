//! `extractNameForMember`: the name a class member is declared or reached by, when it can be read from the source.
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::writes::syntax::js_number;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Key {
    Public(String),
    Private(String),
}

#[derive(Clone)]
pub struct Name<'v> {
    pub key: Key,
    /// The name as a finding shows it.
    pub text: String,
    pub node: Node<'v>,
}

/// `literal.value.toString()`, and `null` for a value that is null.
fn literal_text(literal: Node) -> Option<String> {
    match literal.get("value") {
        Value::Number(number) => Some(js_number(number)),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Text(..) => literal.text("value").map(|text| text.into_owned()),
        _ if literal.get("bigint") != Value::Null => literal.text("bigint").map(|text| text.into_owned()),
        _ if literal.get("regex") != Value::Null => literal.text("raw").map(|raw| raw.into_owned()),
        _ => Some("null".to_string()),
    }
}

fn computed_text(node: Node) -> Option<String> {
    match node.kind() {
        "Literal" => literal_text(node),
        "TemplateLiteral" if node.nodes("expressions").is_empty() => {
            let Value::Node(index) = node.nodes("quasis").first()?.get("value") else {
                return None;
            };
            Some(node.view.at(index).text("raw")?.into_owned())
        }
        _ => None,
    }
}

/// The name of a member's key or of the property of a member expression.
pub fn member_name(node: Node, computed: bool) -> Option<Name> {
    if computed || node.is("Literal") {
        let text = computed_text(node)?;
        return Some(Name {
            key: Key::Public(text.clone()),
            text,
            node,
        });
    }
    let name = node.name()?.into_owned();
    Some(if node.is("PrivateIdentifier") {
        Name {
            text: format!("#{name}"),
            key: Key::Private(name),
            node,
        }
    } else {
        Name {
            key: Key::Public(name.clone()),
            text: name,
            node,
        }
    })
}
