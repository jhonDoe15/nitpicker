//! Where a lookup's answer goes: a name only checked against a collection built before the walk, and the places a
//! lookup can sit. Ported from `type-lookups/name-filters.mts` and `lookup-sites.mts`.
use super::syntax_tests::{TestScope, is_kind_test};
use crate::engine::nodes::highest;
use crate::typescript::rules::support::nodes::{NULLISH_WRAPPERS, is_function};
use crate::typescript::rules::support::scope::{Reference, Scopes};
use crate::typescript::rules::support::view::Node;

const EQUALITY: [&str; 4] = ["===", "!==", "==", "!="];
const LOOPS: [&str; 6] = [
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
    "SwitchStatement",
];
const COLLECTION_READS: [&str; 2] = ["has", "get"];
const COLLECTION_WRITES: [&str; 6] = ["add", "set", "delete", "clear", "push", "splice"];
const NAME_PROPERTIES: [&str; 2] = ["name", "property"];
const SAFE_PARENTS: [&str; 5] = [
    "VariableDeclarator",
    "VariableDeclaration",
    "ExpressionStatement",
    "CallExpression",
    "ReturnStatement",
];

fn is_wrapper(node: Node) -> bool {
    NULLISH_WRAPPERS.contains(&node.kind())
}

fn outermost(node: Node) -> Node {
    highest(node, Node::parent, |parent, _| is_wrapper(*parent))
}
pub fn declared_name(lookup: Node) -> Option<Node> {
    let value = outermost(lookup);
    let parent = value
        .parent()
        .filter(|parent| parent.is("VariableDeclarator") && parent.node("init") == Some(value))?;
    let id_ok = parent.node("id").is_some_and(|id| id.is("Identifier"));
    (id_ok && parent.parent()?.nodes("declarations").len() == 1).then_some(parent)
}

pub fn is_inner_loop_exit(node: Node, walk_body: Node) -> bool {
    let ancestors: Vec<Node> = node.ancestors().collect();
    let end = ancestors
        .iter()
        .position(|ancestor| *ancestor == walk_body)
        .unwrap_or(0);
    ancestors[..end].iter().any(|ancestor| LOOPS.contains(&ancestor.kind()))
}

fn outermost_function(node: Node) -> Option<Node> {
    std::iter::once(node)
        .chain(node.ancestors())
        .filter(|ancestor| is_function(*ancestor))
        .last()
}

fn is_nullish(side: Node) -> bool {
    (side.is("Identifier") && side.name().as_deref() == Some("undefined")) || side.is_null_value()
}

fn is_presence_use(parent: Node, value: Node) -> bool {
    let operator = parent.text("operator");
    let operator = operator.as_deref().unwrap_or("");
    match parent.kind() {
        "UnaryExpression" => operator == "!",
        "IfStatement" | "ConditionalExpression" => parent.node("test") == Some(value),
        "LogicalExpression" => operator == "&&" && parent.node("left") == Some(value),
        "BinaryExpression" => {
            EQUALITY.contains(&operator)
                && [parent.node("left"), parent.node("right")]
                    .into_iter()
                    .flatten()
                    .any(is_nullish)
        }
        "CallExpression" => {
            parent
                .node("callee")
                .is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Boolean"))
                && parent.nodes("arguments").len() == 1
        }
        _ => false,
    }
}

fn is_presence_only(node: Node) -> bool {
    let value = outermost(node);
    value.parent().is_some_and(|parent| is_presence_use(parent, value))
}

fn is_plain_walk_name(scope: &TestScope, node: Node) -> bool {
    if node.is("Identifier") {
        return node.name().as_deref() == Some(scope.walk.node_name.as_str())
            && scope.walk.selector.as_deref() == Some("Identifier");
    }
    node.is("MemberExpression")
        && !node.flag("computed")
        && node.node("object").is_some_and(|object| {
            object.is("Identifier") && object.name().as_deref() == Some(scope.walk.node_name.as_str())
        })
        && node.node("property").is_some_and(|property| {
            property.is("Identifier")
                && property
                    .name()
                    .is_some_and(|name| NAME_PROPERTIES.contains(&name.as_ref()))
        })
}

fn is_mapped_node(scope: &TestScope, node: Node) -> bool {
    let arguments = node.nodes("arguments");
    let Some(callee) = node.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let mapped = callee.node("object").is_some_and(|object| {
        object.is("MemberExpression")
            && !object.flag("computed")
            && object.node("property").is_some_and(|property| {
                property.is("Identifier") && property.name().as_deref() == Some("esTreeNodeToTSNodeMap")
            })
    });
    mapped
        && arguments
            .first()
            .is_some_and(|first| !first.is("SpreadElement") && is_plain_walk_name(scope, *first))
}

fn is_walk_name(scope: &TestScope, node: Node) -> bool {
    if node.is("CallExpression") {
        is_mapped_node(scope, node)
    } else {
        is_plain_walk_name(scope, node)
    }
}

fn is_write_call(identifier: Node) -> bool {
    let member = outermost(identifier).parent();
    let call = member.and_then(|member| member.parent());
    match (member, call) {
        (Some(member), Some(call)) => {
            member.is("MemberExpression")
                && !member.flag("computed")
                && member.node("property").is_some_and(|property| {
                    property.is("Identifier")
                        && property
                            .name()
                            .is_some_and(|name| COLLECTION_WRITES.contains(&name.as_ref()))
                })
                && call.is("CallExpression")
                && call.node("callee") == Some(member)
        }
        _ => false,
    }
}

fn is_written_inside(scopes: &Scopes, symbol: oxc_semantic::SymbolId, region: Node) -> bool {
    let defs = scopes.defs(symbol);
    scopes.references(symbol).iter().any(|reference: &Reference| {
        let identifier = reference.identifier;
        if !region.contains(identifier) {
            return false;
        }
        let init = defs.iter().any(|definition| definition.name == identifier);
        (reference.write && !init) || is_write_call(identifier)
    })
}

fn outer_collection_read(scope: &TestScope, usage: Node) -> bool {
    let argument = outermost(usage);
    let Some(call) = argument.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    if call.nodes("arguments").first() != Some(&argument) {
        return false;
    }
    let Some(callee) = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
    else {
        return false;
    };
    let reads = callee.node("property").is_some_and(|property| {
        property.is("Identifier")
            && property
                .name()
                .is_some_and(|name| COLLECTION_READS.contains(&name.as_ref()))
    });
    let Some(collection) = callee.node("object").filter(|object| object.is("Identifier")) else {
        return false;
    };
    if !reads {
        return false;
    }
    let Some(symbol) = scope.scopes.declared_named(collection) else {
        return false;
    };
    let Some(definition) = scope.scopes.defs(symbol).into_iter().next() else {
        return false;
    };
    if scope.walk.body.contains(definition.name) {
        return false;
    }
    let region = outermost_function(scope.walk.body).or_else(|| scope.walk.body.ancestors().last());
    region.is_some_and(|region| !is_written_inside(scope.scopes, symbol, region))
}

fn only_filters_by_collection(scope: &TestScope, lookup: Node) -> bool {
    let Some(declarator) = declared_name(lookup) else {
        return outer_collection_read(scope, lookup);
    };
    let Some(id) = declarator.node("id") else { return false };
    let symbol = scope.scopes.declared_named(id);
    let uses: Vec<Reference> = symbol
        .map(|symbol| scope.scopes.references(symbol))
        .unwrap_or_default()
        .into_iter()
        .filter(|reference| reference.read || reference.as_type)
        .collect();
    declarator
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"))
        && uses.iter().any(|usage| outer_collection_read(scope, usage.identifier))
        && uses
            .iter()
            .all(|usage| outer_collection_read(scope, usage.identifier) || is_presence_only(usage.identifier))
}

fn earlier_statement_is_kind(scope: &TestScope, statement: Node) -> bool {
    if statement.is("IfStatement") {
        return statement.node("test").is_some_and(|test| is_kind_test(scope, test));
    }
    matches!(statement.kind(), "VariableDeclaration" | "ExpressionStatement")
}

fn step_is_kind_only(scope: &TestScope, current: Node, child: Node) -> bool {
    match current.kind() {
        "IfStatement" => {
            current.node("test") == Some(child) || current.node("test").is_some_and(|test| is_kind_test(scope, test))
        }
        "BlockStatement" => {
            let body = current.nodes("body");
            let end = body
                .iter()
                .position(|statement| *statement == child)
                .unwrap_or(body.len().saturating_sub(1));
            body[..end]
                .iter()
                .all(|statement| earlier_statement_is_kind(scope, *statement))
        }
        "LogicalExpression" => {
            current.text("operator").as_deref() == Some("&&")
                && (current.node("left") == Some(child)
                    || current.node("left").is_some_and(|left| is_kind_test(scope, left)))
        }
        kind => is_wrapper(current) || SAFE_PARENTS.contains(&kind),
    }
}

fn only_kind_tests_before(scope: &TestScope, lookup: Node) -> bool {
    let path: Vec<Node> = std::iter::once(lookup).chain(lookup.ancestors()).collect();
    let Some(end) = path.iter().position(|node| *node == scope.walk.body) else {
        return false;
    };
    path[1..end + 1]
        .iter()
        .enumerate()
        .all(|(index, parent)| step_is_kind_only(scope, *parent, path[index]))
}

pub fn filters_by_outer_collection(scope: &TestScope, lookup: Node) -> bool {
    let arguments = lookup.nodes("arguments");
    let Some(argument) = arguments.first() else {
        return false;
    };
    is_walk_name(scope, *argument)
        && only_filters_by_collection(scope, lookup)
        && only_kind_tests_before(scope, outermost(lookup))
}
