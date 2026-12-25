//! The small node readers of `test-code-analysis.mts` and `constant-resolution.mts` the process rules use:
//! property and member names, null literals and the scope that holds a node's variables.
use crate::typescript::rules::support::view::{Node, Value};

/// `propertyKeyName`: the key of a property as text, a plain identifier unless the key is computed.
pub fn property_key_name(property: Node) -> Option<String> {
    let key = property.node("key")?;
    if key.is("Identifier") && !property.flag("computed") {
        return key.name().map(|name| name.into_owned());
    }
    if !key.is("Literal") {
        return None;
    }
    if let Some(bigint) = key.text("bigint") {
        return Some(bigint.into_owned());
    }
    match key.get("value") {
        Value::Text(..) => key.text("value").map(|text| text.into_owned()),
        Value::Number(number) if number.fract() == 0.0 && number.abs() < 1e21 => Some(format!("{}", number as i128)),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Null => key.text("raw").map(|raw| raw.into_owned()),
        _ => None,
    }
}

/// `memberName` of `test-code-analysis.mts`: the property of a member, a string literal when it is computed.
pub fn member_name(member: Node) -> Option<String> {
    if !member.is("MemberExpression") {
        return None;
    }
    let property = member.node("property")?;
    if !member.flag("computed") {
        return property
            .is("Identifier")
            .then(|| property.name().map(|name| name.into_owned()))
            .flatten();
    }
    let text = property.is("Literal") && matches!(property.get("value"), Value::Text(..));
    if text {
        property.text("value").map(|value| value.into_owned())
    } else {
        None
    }
}

/// Whether a node's value is `null`.
pub fn is_null_literal(node: Node) -> bool {
    node.is_null_value()
}

/// The function, static block, field initializer, namespace or program whose scope holds a node's variables.
pub fn variable_scope(node: Node) -> Option<Node> {
    let mut child = node;
    for ancestor in node.ancestors() {
        let field = (ancestor.is("PropertyDefinition") || ancestor.is("AccessorProperty"))
            && ancestor.node("value") == Some(child);
        let holds = matches!(
            ancestor.kind(),
            "FunctionDeclaration"
                | "FunctionExpression"
                | "ArrowFunctionExpression"
                | "StaticBlock"
                | "TSModuleDeclaration"
                | "Program"
        );
        if field || holds {
            return Some(ancestor);
        }
        child = ancestor;
    }
    None
}
