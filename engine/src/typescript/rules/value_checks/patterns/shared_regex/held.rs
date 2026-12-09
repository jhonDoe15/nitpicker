//! `heldRegex` of `regex-bindings.mts`: the regex a name or member holds, found without type information.
use super::flow::enclosing_scope;
use crate::typescript::rules::security_values::{resolve_constant, string_value, unwrapped, variable_of};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

pub struct Held<'v> {
    pub creation: Node<'v>,
    pub flag: char,
}

fn literal_flags(node: Node) -> Option<String> {
    if !node.is("Literal") {
        return None;
    }
    match node.get("regex") {
        Value::Node(index) => Some(node.view.at(index).text("flags").map(|flags| flags.into_owned()).unwrap_or_default()),
        _ => None,
    }
}

fn is_regexp_call(node: Node) -> bool {
    (node.is("NewExpression") || node.is("CallExpression"))
        && node.node("callee").is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("RegExp"))
}

fn creation_flags<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<String> {
    let target = unwrapped(node);
    if let Some(flags) = literal_flags(target) {
        return Some(flags);
    }
    if !is_regexp_call(target) {
        return None;
    }
    let arguments = target.list("arguments");
    let pattern = *arguments.first()?;
    if let Some(Some(flags)) = arguments.get(1) {
        return string_value(resolve_constant(scopes, Some(*flags)));
    }
    Some(pattern.and_then(literal_flags).unwrap_or_default())
}

fn stateful_flag(flags: Option<String>) -> Option<char> {
    let flags = flags?;
    ['g', 'y'].into_iter().find(|flag| flags.contains(*flag))
}

fn property_name(member: Node) -> Option<String> {
    let property = member.node("property")?;
    if member.flag("computed") {
        return string_value(Some(property));
    }
    property.name().map(|name| name.into_owned())
}

fn key_name(key: Option<Node>) -> Option<String> {
    key.filter(|key| key.is("Identifier") || key.is("PrivateIdentifier")).and_then(|key| key.name()).map(|name| name.into_owned())
}

fn enclosing_class(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| ancestor.is("ClassBody"))?.parent()
}

fn constructor_assignment<'s>(class: Node<'s>, name: &str) -> Option<Node<'s>> {
    let members = class.node("body")?.nodes("body");
    let constructor = members.into_iter().find(|member| member.is("MethodDefinition") && member.text("kind").as_deref() == Some("constructor"))?;
    let statements = constructor.node("value").and_then(|value| value.node("body")).map(|body| body.nodes("body")).unwrap_or_default();
    statements.into_iter().filter(|statement| statement.is("ExpressionStatement")).filter_map(|statement| statement.node("expression")).find_map(|expression| {
        let left = expression.node("left").filter(|left| expression.is("AssignmentExpression") && left.is("MemberExpression"))?;
        let on_this = left.node("object").is_some_and(|object| object.is("ThisExpression"));
        if on_this && property_name(left).as_deref() == Some(name) { expression.node("right") } else { None }
    })
}

fn class_member_value<'s>(class: Node<'s>, name: &str, is_static: bool) -> Option<Node<'s>> {
    let members = class.node("body").map(|body| body.nodes("body")).unwrap_or_default();
    let member = members.into_iter().find(|member| {
        member.is("PropertyDefinition") && !member.flag("computed") && member.flag("static") == is_static && key_name(member.node("key")).as_deref() == Some(name)
    });
    if let Some(value) = member.and_then(|member| member.node("value")) {
        return Some(value);
    }
    if is_static { None } else { constructor_assignment(class, name) }
}

fn only_definition<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<(SymbolId, Def<'s>)> {
    let symbol = variable_of(scopes, identifier)?;
    let mut definitions = scopes.defs(symbol);
    if definitions.len() != 1 {
        return None;
    }
    definitions.pop().map(|definition| (symbol, definition))
}

/// typescript-eslint does not write a target behind `satisfies` or stacked wrappers.
fn counted_write(identifier: Node) -> bool {
    let mut outer = identifier;
    let (mut wrappers, mut satisfies) = (0, false);
    while let Some(parent) = outer.parent().filter(|parent| parent.node("expression") == Some(outer)) {
        match parent.kind() {
            "TSSatisfiesExpression" => satisfies = true,
            "TSAsExpression" | "TSNonNullExpression" | "TSTypeAssertion" => {}
            _ => break,
        }
        wrappers += 1;
        outer = parent;
    }
    let target = outer.parent().is_some_and(|parent| {
        parent.is("UpdateExpression") || (parent.is("AssignmentExpression") && parent.node("left") == Some(outer))
    });
    !(target && (satisfies || wrappers > 1))
}

fn variable_value<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let (symbol, definition) = only_definition(scopes, identifier)?;
    if definition.kind != DefKind::Variable || !definition.node.node("id").is_some_and(|id| id.is("Identifier")) {
        return None;
    }
    let writes = scopes.references(symbol).into_iter().filter(|reference| reference.write && counted_write(reference.identifier)).count();
    if writes <= 1 { definition.node.node("init") } else { None }
}

fn object_property_value<'s>(object: Node<'s>, name: &str) -> Option<Node<'s>> {
    let property = object.nodes("properties").into_iter().find(|property| {
        property.is("Property")
            && !property.flag("computed")
            && property.text("kind").as_deref() == Some("init")
            && property.node("key").and_then(|key| key_name(Some(key)).or_else(|| string_value(Some(key)))).as_deref() == Some(name)
    })?;
    property.node("value")
}

fn this_member_value<'s>(member: Node<'s>, name: &str) -> Option<Node<'s>> {
    let class = enclosing_class(member)?;
    let is_static = enclosing_scope(member).and_then(|scope| scope.parent()).is_some_and(|holder| holder.flag("static"));
    class_member_value(class, name, is_static)
}

fn member_value<'s>(scopes: &Scopes<'_, 's>, member: Node<'s>) -> Option<Node<'s>> {
    let name = property_name(member)?;
    let object = unwrapped(member.node("object")?);
    if object.is("ThisExpression") {
        return this_member_value(member, &name);
    }
    if !object.is("Identifier") {
        return None;
    }
    if let Some((_, definition)) = only_definition(scopes, object)
        && definition.kind == DefKind::ClassName
    {
        return class_member_value(definition.node, &name, true);
    }
    let value = unwrapped(variable_value(scopes, object)?);
    if value.is("ObjectExpression") { object_property_value(value, &name) } else { None }
}

fn held_value<'s>(scopes: &Scopes<'_, 's>, target: Node<'s>) -> Option<Node<'s>> {
    if target.is("Identifier") {
        return variable_value(scopes, target);
    }
    if target.is("MemberExpression") { member_value(scopes, target) } else { None }
}

pub fn held_regex<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Held<'s>> {
    let value = held_value(scopes, unwrapped(node))?;
    let flag = stateful_flag(creation_flags(scopes, value))?;
    Some(Held { creation: unwrapped(value), flag })
}
