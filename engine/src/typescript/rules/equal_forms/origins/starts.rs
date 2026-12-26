//! The code that makes a missing value or a hole.
use super::{Facts, Node, is_global, member_name, returns_of};
use crate::typescript::types::tables::type_flags;

/// `let first!: Line` or `let first: Line`, which other functions can read before it is written.
pub fn starts_empty(declarator: Node) -> bool {
    let Some(declaration) = declarator.parent().filter(|_| declarator.is("VariableDeclarator")) else {
        return false;
    };
    let is_filled_by_loop = declaration.parent().is_some_and(|outer| {
        matches!(outer.kind(), "ForOfStatement" | "ForInStatement") && outer.node("left") == Some(declaration)
    });
    declarator.node("init").is_none() && !is_filled_by_loop && !declaration.flag("declare")
}

/// `[first] = list`, `{ 0: first } = list` and `{ [key]: first } = table` read an element.
pub fn takes_element(name: Node) -> bool {
    name.parent().is_some_and(|parent| match parent.kind() {
        "ArrayPattern" => true,
        "Property" => parent.flag("computed") || parent.node("key").is_some_and(|key| !key.is("Identifier")),
        _ => false,
    })
}

/// `new Array(3)` or `Array(3)`.
pub fn makes_holes(facts: Facts, call: Node) -> bool {
    let callee = call.node("callee");
    callee.is_some_and(|callee| callee.name().as_deref() == Some("Array") && is_global(facts.scopes, callee))
}

/// `list[i] = value`, `list.length = n` and `delete list[i]` can all leave a hole; `list.length = 0` cannot.
pub fn is_hole_write(facts: Facts, list: Node) -> bool {
    let member = list
        .parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(list));
    let Some(member) = member else { return false };
    let is_length = member_name(member).as_deref() == Some("length");
    let writes = member.parent().is_some_and(|parent| match parent.kind() {
        "AssignmentExpression" => {
            let empties = is_length && parent.node("right").is_some_and(|right| facts.source(right) == "0");
            parent.node("left") == Some(member) && !empties
        }
        "UpdateExpression" => true,
        "UnaryExpression" => parent.text("operator").as_deref() == Some("delete"),
        _ => false,
    });
    writes && (is_length || member.flag("computed"))
}

/// `value!` or `value as Row` where the type of the value says that it can be missing.
pub fn drops_missing(facts: Facts, assertion: Node) -> bool {
    let Some(value) = assertion.node("expression") else {
        return true;
    };
    let mut types = facts.types.borrow_mut();
    let Some(kind) = types.type_at(value.start(), value.end()) else {
        return false;
    };
    types
        .parts(&kind)
        .iter()
        .any(|part| part.flags & (type_flags::UNDEFINED | type_flags::NULL) != 0)
}

/// `filter(Boolean)`, `filter((row) => row)`, `filter((row) => !!row)` or `filter((row) => row !== undefined)`.
/// `row !== null` is none, since it lets `undefined` through; `row != null` is one.
pub fn is_presence_test(facts: Facts, test: Node) -> bool {
    if test.name().as_deref() == Some("Boolean") {
        return is_global(facts.scopes, test);
    }
    let Some(name) = test
        .nodes("params")
        .first()
        .and_then(crate::typescript::rules::support::view::Node::name)
    else {
        return false;
    };
    let answers = returns_of(test);
    let [answer] = answers.as_slice() else { return false };
    let is_name = |node: Option<Node>| node.is_some_and(|node| node.name().as_deref() == Some(&*name));
    let is_undefined = |node: Node| facts.source(node) == "undefined";
    match answer.kind() {
        "UnaryExpression" => answer
            .node("argument")
            .is_some_and(|inner| inner.is("UnaryExpression") && is_name(inner.node("argument"))),
        "BinaryExpression" => {
            let is_loose = answer.text("operator").as_deref() == Some("!=");
            let is_compared = is_loose || answer.text("operator").as_deref() == Some("!==");
            let removes = |right: Node| is_undefined(right) || (is_loose && right.is_null_value());
            is_compared && is_name(answer.node("left")) && answer.node("right").is_some_and(removes)
        }
        _ => is_name(Some(*answer)),
    }
}

/// `new Set(list)`, whose elements are those of the list.
pub fn copies_list(facts: Facts, call: Node) -> bool {
    let callee = call.node("callee");
    callee.is_some_and(|callee| callee.name().as_deref() == Some("Set") && is_global(facts.scopes, callee))
}
