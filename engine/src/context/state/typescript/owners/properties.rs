//! The properties a TypeScript class declares.
use super::{members, name_of};
use crate::typescript::rules::support::view::Node;

pub struct Property<'v> {
    pub name: String,
    pub node: Node<'v>,
    pub value: Option<Node<'v>>,
    pub private: bool,
    pub constructor: bool,
}

fn hidden(node: Node, name: &str) -> bool {
    name.starts_with('#') || node.text("accessibility").is_some_and(|it| it == "private")
}

pub fn properties(class: Node) -> Vec<Property> {
    members(class).into_iter().flat_map(declared_by).collect()
}

/// The properties a class member declares: itself, or those of a constructor's parameters.
fn declared_by(member: Node) -> Vec<Property> {
    if member.is("PropertyDefinition") {
        let name = member.node("key").and_then(name_of);
        let property = name.map(|name| Property {
            private: hidden(member, &name),
            name,
            node: member,
            value: member.node("value"),
            constructor: false,
        });
        return property.into_iter().collect();
    }
    if member.text("kind").is_none_or(|kind| kind != "constructor") {
        return Vec::new();
    }
    let parameters = member.node("value").map_or_default(|value| value.nodes("params"));
    parameters
        .into_iter()
        .filter(|it| it.is("TSParameterProperty"))
        .filter_map(|node| {
            let parameter = node.node("parameter")?;
            let value = parameter.node("left").unwrap_or(parameter);
            let name = name_of(value)?;
            Some(Property {
                private: hidden(node, &name),
                name,
                node,
                value: Some(value),
                constructor: true,
            })
        })
        .collect()
}
