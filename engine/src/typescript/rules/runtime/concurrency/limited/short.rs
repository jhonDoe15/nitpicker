//! `collections/outside/`: lists that stay short for a reason stated outside the loop over them: a tuple type, a
//! constant of another file, or a size checked before the call.
use crate::typescript::rules::fan_out::resolve::{Env, is_function_node, member_name, skipped};
use crate::typescript::rules::lookups::fixed::Fixed;
use crate::typescript::rules::runtime::walk::walk;
use crate::typescript::rules::support::declared::{Declared, Module, annotation_of, constant_value, declaration_of};
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::view::{Node, Value};

const SAME_OR_FEWER: [&str; 6] = ["filter", "map", "sort", "toSorted", "reverse", "toReversed"];
const GROWS: [&str; 3] = ["push", "unshift", "splice"];
const MAX_STEPS: usize = 6;

pub fn is_imported_constant(module: Module, target: Node) -> bool {
    if !target.is("Identifier") && !target.is("MemberExpression") {
        return false;
    }
    let mut fixed = false;
    declaration_of(module, target, &mut |declared| {
        let Declared::Here(place, definition) = declared else { return };
        if !place.imported {
            return;
        }
        let env = Env { scopes: place.scopes, source: "" };
        fixed = definition.node.is("TSEnumDeclaration") || constant_value(definition).is_some_and(|value| Fixed { env: &env }.is_fixed(value));
    });
    fixed
}

fn is_tuple_type(module: Module, stated: Node, left: usize) -> bool {
    let stated = unparenthesized_type(stated);
    let Some(left) = left.checked_sub(1) else { return false };
    match stated.kind() {
        "TSTupleType" => stated.nodes("elementTypes").iter().all(|element| !element.is("TSRestType")),
        "TSTypeOperator" => {
            stated.text("operator").as_deref() == Some("readonly") && stated.node("typeAnnotation").is_some_and(|inner| is_tuple_type(module, inner, left))
        }
        "TSTypeReference" => is_tuple_alias(module, stated, left),
        _ => false,
    }
}

fn is_tuple_alias(module: Module, stated: Node, left: usize) -> bool {
    let name = stated.node("typeName").filter(|name| name.is("Identifier") && stated.node("typeArguments").is_none());
    let Some(name) = name else { return false };
    let mut tuple = false;
    declaration_of(module, name, &mut |declared| {
        let Declared::Here(place, definition) = declared else { return };
        let aliased = definition.node.node("typeAnnotation").filter(|_| definition.node.is("TSTypeAliasDeclaration"));
        tuple = aliased.is_some_and(|aliased| is_tuple_type(place, aliased, left));
    });
    tuple
}

pub fn is_tuple<'v>(env: &Env<'_, '_, 'v>, module: Module, target: Node<'v>) -> bool {
    let definition = Some(target).filter(|target| target.is("Identifier")).and_then(|target| env.single_def(target));
    definition.and_then(|definition| annotation_of(definition.name)).is_some_and(|stated| is_tuple_type(module, stated, MAX_STEPS + 1))
}

fn list_of(collection: Node) -> Node {
    let mut node = skipped(collection);
    loop {
        let callee = node.node("callee").filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
        let keeps = callee.filter(|callee| member_name(*callee).is_some_and(|name| SAME_OR_FEWER.contains(&name.as_str())));
        let Some(owner) = keeps.and_then(|callee| callee.node("object")) else { return node };
        node = skipped(owner);
    }
}

fn exits(node: Node) -> bool {
    let last = if node.is("BlockStatement") { node.nodes("body").last().copied() } else { Some(node) };
    last.is_some_and(|last| last.is("ReturnStatement") || last.is("ThrowStatement"))
}

fn is_small(most: Node) -> bool {
    most.is("Literal") && matches!(most.get("value"), Value::Number(value) if value == 0.0 || value == 1.0)
}

fn limits<'v>(env: &Env<'_, '_, 'v>, test: Node<'v>, list: &str) -> bool {
    let (Some(left), Some(right), Some(operator)) = (test.node("left"), test.node("right"), test.text("operator")) else { return false };
    if test.is("LogicalExpression") {
        return operator == "||" && (limits(env, left, list) || limits(env, right, list));
    }
    let (size, most) = if operator.starts_with('>') { (left, right) } else { (right, left) };
    let of_list = size.is("MemberExpression")
        && member_name(size).as_deref() == Some("length")
        && size.node("object").is_some_and(|object| env.text(object) == list);
    test.is("BinaryExpression") && [">", ">=", "<", "<="].contains(&operator.as_ref()) && of_list && Fixed { env }.count_of(Some(most)) && !is_small(most)
}

fn writes(env: &Env, node: Node, list: &str) -> bool {
    if node.is("AssignmentExpression") {
        return node.node("left").is_some_and(|left| env.text(left) == list);
    }
    let callee = node.node("callee").filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
    callee.is_some_and(|callee| {
        member_name(callee).is_some_and(|name| GROWS.contains(&name.as_str())) && callee.node("object").is_some_and(|object| env.text(object) == list)
    })
}

/// The statements that run before `at` within its function, the outermost first.
fn earlier(at: Node) -> Vec<Node> {
    let mut found = Vec::new();
    for node in std::iter::once(at).chain(at.ancestors()) {
        if is_function_node(node) {
            break;
        }
        let parent = node.parent().filter(|parent| parent.is("BlockStatement") || parent.is("Program"));
        if let Some(parent) = parent {
            let before = parent.nodes("body").into_iter().take_while(|statement| *statement != node);
            found.splice(0..0, before);
        }
    }
    found
}

pub fn is_checked_size<'v>(env: &Env<'_, '_, 'v>, collection: Node<'v>, at: Node<'v>) -> bool {
    let list = env.text(list_of(collection));
    let before = earlier(at);
    let is_check = |node: &Node<'v>| {
        let parts = node.node("test").zip(node.node("consequent")).filter(|_| node.is("IfStatement"));
        parts.is_some_and(|(test, consequent)| exits(consequent) && limits(env, test, list))
    };
    let Some(check) = before.iter().rposition(is_check) else { return false };
    !before[check + 1..].iter().any(|node| walk(*node, |_| false).into_iter().any(|part| writes(env, part, list)))
}
