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
const MOST_AT_ONCE: f64 = 100.0;

fn is_written_list(value: Node) -> bool {
    let value = skipped(value);
    if value.is("ArrayExpression") {
        let elements = value.list("elements");
        return !elements.is_empty()
            && elements
                .iter()
                .all(|element| element.is_some_and(|element| !element.is("SpreadElement")));
    }
    let properties = value.nodes("properties");
    value.is("ObjectExpression") && !properties.is_empty() && properties.iter().all(|property| property.is("Property"))
}

pub fn is_imported_list(module: Module, target: Node) -> bool {
    if !target.is("Identifier") && !target.is("MemberExpression") {
        return false;
    }
    let mut fixed = false;
    declaration_of(module, target, &mut |declared| {
        let Declared::Here(place, definition) = declared else {
            return;
        };
        fixed = place.imported
            && (definition.node.is("TSEnumDeclaration") || constant_value(definition).is_some_and(is_written_list));
    });
    fixed
}

fn is_tuple_type(module: Module, stated: Node, left: usize) -> bool {
    let stated = unparenthesized_type(stated);
    let Some(left) = left.checked_sub(1) else { return false };
    match stated.kind() {
        "TSTupleType" => stated
            .nodes("elementTypes")
            .iter()
            .all(|element| !element.is("TSRestType")),
        "TSTypeOperator" => {
            stated.text("operator").as_deref() == Some("readonly")
                && stated
                    .node("typeAnnotation")
                    .is_some_and(|inner| is_tuple_type(module, inner, left))
        }
        "TSTypeReference" => is_tuple_alias(module, stated, left),
        _ => false,
    }
}

fn is_tuple_alias(module: Module, stated: Node, left: usize) -> bool {
    let name = stated
        .node("typeName")
        .filter(|name| name.is("Identifier") && stated.node("typeArguments").is_none());
    let Some(name) = name else { return false };
    let mut tuple = false;
    declaration_of(module, name, &mut |declared| {
        let Declared::Here(place, definition) = declared else {
            return;
        };
        let aliased = definition
            .node
            .node("typeAnnotation")
            .filter(|_| definition.node.is("TSTypeAliasDeclaration"));
        tuple = aliased.is_some_and(|aliased| is_tuple_type(place, aliased, left));
    });
    tuple
}

pub fn is_tuple<'v>(env: &Env<'_, '_, 'v>, module: Module, target: Node<'v>) -> bool {
    let definition = Some(target)
        .filter(|target| target.is("Identifier"))
        .and_then(|target| env.single_def(target));
    definition
        .and_then(|definition| annotation_of(definition.name))
        .is_some_and(|stated| is_tuple_type(module, stated, MAX_STEPS + 1))
}

fn list_of(collection: Node) -> Node {
    let mut node = skipped(collection);
    loop {
        let callee = node
            .node("callee")
            .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
        let keeps =
            callee.filter(|callee| member_name(*callee).is_some_and(|name| SAME_OR_FEWER.contains(&name.as_str())));
        let Some(owner) = keeps.and_then(|callee| callee.node("object")) else {
            return node;
        };
        node = skipped(owner);
    }
}

fn exits(node: Node) -> bool {
    let last = if node.is("BlockStatement") {
        node.nodes("body").last().copied()
    } else {
        Some(node)
    };
    last.is_some_and(|last| last.is("ReturnStatement") || last.is("ThrowStatement"))
}

fn is_small(most: Node) -> bool {
    most.is("Literal") && matches!(most.get("value"), Value::Number(value) if value == 0.0 || value == 1.0)
}

/// The list a size check is about: its text, and the name it starts from.
struct List<'a, 'v> {
    text: &'a str,
    root: Node<'v>,
}

fn root_of(node: Node) -> Node {
    let mut root = node;
    while let Some(object) = root.node("object").filter(|_| root.is("MemberExpression")) {
        root = object;
    }
    root
}

fn declaration_name<'v>(env: &Env<'_, '_, 'v>, node: Node<'v>) -> Option<Node<'v>> {
    Some(node)
        .filter(|node| node.is("Identifier"))
        .and_then(|node| env.first_def(node))
        .map(|definition| definition.name)
}

/// The number a constant of another file is set to, when it is written there without names.
fn imported_number(module: Module, target: Node) -> Option<f64> {
    if !target.is("Identifier") && !target.is("MemberExpression") {
        return None;
    }
    let mut number = None;
    declaration_of(module, target, &mut |declared| {
        let Declared::Here(place, definition) = declared else {
            return;
        };
        let written = constant_value(definition)
            .map(skipped)
            .filter(|value| place.imported && !walk(*value, |_| false).into_iter().any(|part| part.is("Identifier")));
        number = written.and_then(|value| {
            Env {
                scopes: place.scopes,
                source: "",
            }
            .constant_number(Some(value))
        });
    });
    number
}

fn is_large<'v>(env: &Env<'_, '_, 'v>, module: Module, most: Node<'v>, operator: &str) -> bool {
    let Some(named) = env.resolve_constant(Some(skipped(most))) else {
        return false;
    };
    let value = env
        .constant_number(Some(named))
        .or_else(|| imported_number(module, named));
    let allowed = if operator.ends_with('=') {
        MOST_AT_ONCE + 1.0
    } else {
        MOST_AT_ONCE
    };
    value.is_some_and(|value| value > allowed)
}

fn limits<'v>(env: &Env<'_, '_, 'v>, module: Module, test: Node<'v>, list: &List<'_, 'v>) -> bool {
    let (Some(left), Some(right), Some(operator)) = (test.node("left"), test.node("right"), test.text("operator"))
    else {
        return false;
    };
    if test.is("LogicalExpression") {
        return operator == "||" && (limits(env, module, left, list) || limits(env, module, right, list));
    }
    let (size, most) = if operator.starts_with('>') {
        (left, right)
    } else {
        (right, left)
    };
    let of_list = size.is("MemberExpression")
        && member_name(size).as_deref() == Some("length")
        && size.node("object").is_some_and(|object| {
            env.text(object) == list.text && declaration_name(env, root_of(object)) == declaration_name(env, list.root)
        });
    test.is("BinaryExpression")
        && [">", ">=", "<", "<="].contains(&operator.as_ref())
        && of_list
        && Fixed { env }.count_of(Some(most))
        && !is_small(most)
        && !is_large(env, module, most, &operator)
}

fn replaces(env: &Env, target: Node, list: &List) -> bool {
    if target.is("MemberExpression") {
        return env.text(target) == list.text;
    }
    let root = env.text(list.root);
    walk(target, |_| false)
        .into_iter()
        .any(|part| part.is("Identifier") && part.name().as_deref() == Some(root))
}

fn writes(env: &Env, node: Node, list: &List) -> bool {
    if node.is("AssignmentExpression") {
        return node.node("left").is_some_and(|left| replaces(env, left, list));
    }
    let callee = node
        .node("callee")
        .filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"));
    callee.is_some_and(|callee| {
        member_name(callee).is_some_and(|name| GROWS.contains(&name.as_str()))
            && callee
                .node("object")
                .is_some_and(|object| env.text(object) == list.text)
    })
}

/// The statements that run before `at` within its function, the outermost first.
fn earlier(at: Node) -> Vec<Node> {
    let mut found = Vec::new();
    for node in std::iter::once(at).chain(at.ancestors()) {
        if is_function_node(node) {
            break;
        }
        let parent = node
            .parent()
            .filter(|parent| parent.is("BlockStatement") || parent.is("Program"));
        if let Some(parent) = parent {
            let before = parent
                .nodes("body")
                .into_iter()
                .take_while(|statement| *statement != node);
            found.splice(0..0, before);
        }
    }
    found
}

pub fn is_checked_size<'v>(env: &Env<'_, '_, 'v>, module: Module, collection: Node<'v>, at: Node<'v>) -> bool {
    let node = list_of(collection);
    let list = List {
        text: env.text(node),
        root: root_of(node),
    };
    let before = earlier(at);
    let is_check = |node: &Node<'v>| {
        let parts = node
            .node("test")
            .zip(node.node("consequent"))
            .filter(|_| node.is("IfStatement"));
        parts.is_some_and(|(test, consequent)| exits(consequent) && limits(env, module, test, &list))
    };
    let Some(check) = before.iter().rposition(is_check) else {
        return false;
    };
    let after = before[check]
        .node("alternate")
        .into_iter()
        .chain(before[check + 1..].iter().copied());
    !after
        .into_iter()
        .any(|node| walk(node, |_| false).into_iter().any(|part| writes(env, part, &list)))
}
