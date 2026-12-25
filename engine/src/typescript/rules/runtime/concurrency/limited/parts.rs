//! `part-variables.mts`: a part of a list that a helper splits by a written size, read one after another in a loop.
use crate::typescript::rules::fan_out::resolve::{is_function_node, member_name, skipped};
use crate::typescript::rules::lookups::fixed::{CHUNKERS, Fixed, called_name, explicit_size};
use crate::typescript::rules::secrets::words::words_of;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::declared::{Module, annotation_of, declaration_of};
use crate::typescript::rules::support::nodes::unparenthesized_type;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::urls::values::string_value;

const PART_WORDS: [&str; 5] = ["chunk", "chunks", "chunked", "batch", "batches"];
const JOINING_WORDS: [&str; 6] = ["merge", "join", "concat", "combine", "flatten", "unchunk"];
const NO_SIZES: [&str; 6] = [
    "ArrayExpression",
    "ArrowFunctionExpression",
    "FunctionDeclaration",
    "FunctionExpression",
    "NewExpression",
    "TemplateLiteral",
];
const OTHER_TYPES: [&str; 8] = [
    "TSArrayType",
    "TSBooleanKeyword",
    "TSNullKeyword",
    "TSStringKeyword",
    "TSTemplateLiteralType",
    "TSTupleType",
    "TSTypeOperator",
    "TSUndefinedKeyword",
];
const OTHER_NAMES: [&str; 5] = ["Array", "Date", "Map", "ReadonlyArray", "Set"];
const LOOPS: [&str; 5] = [
    "ForStatement",
    "ForOfStatement",
    "ForInStatement",
    "WhileStatement",
    "DoWhileStatement",
];

pub fn enclosing_loop_statement(node: Node) -> Option<Node> {
    node.ancestors()
        .find(|each| LOOPS.contains(&each.kind()) || each.kind().contains("Function"))
        .filter(|found| LOOPS.contains(&found.kind()))
}

fn is_part_name(name: &str) -> bool {
    let words = words_of(name);
    let has = |listed: &[&str]| words.iter().any(|word| listed.contains(&word.as_str()));
    CHUNKERS.contains(&name) || (has(&PART_WORDS) && !has(&JOINING_WORDS))
}

fn holds_no_size(stated: Node) -> bool {
    let stated = unparenthesized_type(stated);
    match stated.kind() {
        "TSLiteralType" => string_value(stated.node("literal")).is_some(),
        "TSTypeReference" => name_of(stated.node("typeName")).is_some_and(|name| OTHER_NAMES.contains(&name.as_str())),
        kind => OTHER_TYPES.contains(&kind),
    }
}

/// `isOtherType`: a written type that no size can have. A name that says nothing about it, like `any`, is none.
fn is_other_type(stated: Option<Node>) -> bool {
    stated.map(unparenthesized_type).is_some_and(|stated| {
        if stated.is("TSUnionType") {
            stated.nodes("types").into_iter().all(holds_no_size)
        } else {
            holds_no_size(stated)
        }
    })
}

fn is_stated_otherwise<'v>(fixed: &Fixed<'_, '_, '_, 'v>, node: Node<'v>) -> bool {
    let definition = Some(node)
        .filter(|node| node.is("Identifier"))
        .and_then(|node| fixed.env.single_def(node));
    is_other_type(definition.and_then(|definition| annotation_of(definition.name)))
}

/// `takesSize`: whether the called helper, where it can be read, does not state another type for the argument.
fn takes_size(module: Module, call: Node, index: usize) -> bool {
    let mut other = false;
    if let Some(callee) = call.node("callee") {
        declaration_of(module, callee, &mut |declared| {
            let helper = declared
                .called()
                .filter(|helper| is_function_node(*helper) || helper.is("TSDeclareFunction"));
            let parameter = helper.and_then(|helper| helper.nodes("params").get(index).copied());
            other = is_other_type(
                parameter.and_then(|parameter| parameter.is("Identifier").then(|| annotation_of(parameter)).flatten()),
            );
        });
    }
    !other
}

fn can_be_size<'v>(fixed: &Fixed<'_, '_, '_, 'v>, value: Node<'v>) -> bool {
    match value.kind() {
        "Literal" => matches!(value.get("value"), Value::Number(_)),
        "ObjectExpression" => value.nodes("properties").into_iter().any(|property| {
            property.is("Property") && property.node("value").is_some_and(|value| fixed.numeric(value))
        }),
        kind => !NO_SIZES.contains(&kind) && !is_stated_otherwise(fixed, value),
    }
}

fn is_size<'v>(fixed: &Fixed<'_, '_, '_, 'v>, node: Node<'v>) -> bool {
    fixed.resolved_value(Some(node)).is_some_and(|value| {
        can_be_size(fixed, value) && !is_stated_otherwise(fixed, skipped(node)) && explicit_size(value)
    })
}

fn gets_size<'v>(fixed: &Fixed<'_, '_, '_, 'v>, module: Module, call: Node<'v>) -> bool {
    let arguments = call.nodes("arguments");
    if arguments.len() > 1 {
        return arguments
            .iter()
            .enumerate()
            .skip(1)
            .any(|(index, argument)| is_size(fixed, *argument) && takes_size(module, call, index));
    }
    let of_member = call.node("callee").is_some_and(|callee| callee.is("MemberExpression"));
    of_member && arguments.first().is_some_and(|first| fixed.numeric(*first))
}

fn makes_parts<'v>(fixed: &Fixed<'_, '_, '_, 'v>, module: Module, node: Node<'v>) -> bool {
    let target = fixed
        .resolved_value(Some(node))
        .filter(|target| target.is("CallExpression"));
    target.is_some_and(|target| {
        called_name(target).is_some_and(|name| is_part_name(&name)) && gets_size(fixed, module, target)
    })
}

fn method_owner<'v>(target: Node<'v>, methods: &[&str]) -> Option<Node<'v>> {
    let callee = target
        .node("callee")
        .filter(|callee| target.is("CallExpression") && callee.is("MemberExpression"))?;
    member_name(callee).filter(|name| methods.contains(&name.as_str()))?;
    callee.node("object")
}

/// The list of parts a loop variable stands for, and the loop.
fn loop_part<'v>(fixed: &Fixed<'_, '_, '_, 'v>, identifier: Node<'v>) -> Option<(Node<'v>, Node<'v>)> {
    let definition = fixed
        .env
        .first_def(identifier)
        .filter(|definition| definition.kind == DefKind::Variable)?;
    let declaration = definition.node.parent()?;
    let lp = declaration
        .parent()
        .filter(|lp| lp.is("ForOfStatement") && lp.node("left") == Some(declaration))?;
    let (id, right) = (definition.node.node("id")?, lp.node("right")?);
    if id.is("Identifier") {
        return Some((right, lp));
    }
    let is_value = id.is("ArrayPattern") && id.list("elements").get(1).copied().flatten() == Some(definition.name);
    method_owner(skipped(right), &["entries"])
        .filter(|_| is_value)
        .map(|owner| (owner, lp))
}

fn read_part(target: Node) -> Option<(Node, Node)> {
    let parts = if target.is("MemberExpression") {
        target
            .node("object")
            .filter(|_| target.flag("computed") && member_name(target).is_none())
    } else {
        method_owner(target, &["shift", "pop"])
    };
    parts.zip(enclosing_loop_statement(target))
}

/// `isPartOfList`: a part of a list, in the loop that reads it and that holds `at` as well.
pub fn is_part_of_list<'v>(fixed: &Fixed<'_, '_, '_, 'v>, module: Module, target: Node<'v>, at: Node<'v>) -> bool {
    let part = if target.is("Identifier") {
        loop_part(fixed, target)
    } else {
        read_part(target)
    };
    part.is_some_and(|(parts, lp)| lp.contains(at) && makes_parts(fixed, module, parts))
}
