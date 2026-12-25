//! What nodes are called.
use super::super::view::Node;
use super::name_of;

pub fn name_or_empty(node: Option<Node>) -> String {
    node.and_then(|node| node.name())
        .map(|name| name.into_owned())
        .unwrap_or_default()
}

/// `calleeNameOf` of the part itself: its name, or the property of a plain member access, private names included.
pub fn callee_name(part: Node) -> Option<String> {
    if part.is("Identifier") {
        return name_of(Some(part));
    }
    (part.is("MemberExpression") && !part.flag("computed"))
        .then(|| name_of(part.node("property")))
        .flatten()
}

pub fn identifier_text(node: Option<Node>) -> Option<String> {
    node.filter(|node| node.is("Identifier"))
        .and_then(|node| node.name())
        .map(|name| name.into_owned())
}

pub fn called_method(call: Node) -> Option<String> {
    call.node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| name_of(callee.node("property")))
}

pub fn property_name_of(member: Node) -> Option<String> {
    name_of(member.node("property"))
}

pub fn type_reference_name(kind: Node) -> Option<String> {
    let name = kind
        .node("typeName")
        .filter(|name| kind.is("TSTypeReference") && name.is("Identifier"))?;
    name.name().map(|name| name.into_owned())
}

/// Whether the name is `use`, or `use` followed by a capital letter or a digit.
pub fn is_hook_or_use(name: &str) -> bool {
    name == "use"
        || name
            .strip_prefix("use")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|first| first.is_ascii_uppercase() || first.is_ascii_digit())
}

/// `elementName`: the name of an element written as a plain identifier.
pub fn element_name(opening: Node) -> Option<String> {
    opening
        .node("name")
        .filter(|name| name.is("JSXIdentifier"))
        .and_then(|name| name.name())
        .map(|name| name.into_owned())
}

/// `calleeName` of `call-text.mts`: an identifier, or the plain property of a member, private names left out.
pub fn plain_callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return name_of(Some(callee));
    }
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    name_of(Some(property))
}

/// The name a function has as a declaration or as the whole initializer of a variable.
pub fn declared_function_name(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let declarator = function
        .parent()
        .filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(function))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

/// The name a call calls, as `plain_callee_name` reads it.
pub fn called_name(call: Node) -> Option<String> {
    plain_callee_name(call.node("callee")?)
}

pub fn is_pascal_case(name: &str) -> bool {
    let mut characters = name.chars();
    characters.next().is_some_and(|first| first.is_ascii_uppercase())
        && characters.all(|rest| rest.is_ascii_alphanumeric())
}
