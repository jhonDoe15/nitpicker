//! `arrays/array-bounds.mts`: whether an expression holds an array whose length is only known at run time, and
//! whether the code around a call checks that array's size or splits it into chunks first.
use super::grown::growths_of;
use super::sources::chunks::{chunked_callback, chunked_loop, const_init, decorated, has, is_limited_loader};
use super::sources::fixed_lists::is_fixed_list;
use crate::typescript::rules::queries::chains::chain_steps;
use crate::typescript::rules::security_values::{call_name, defs, is_function_node, member_name, unwrapped};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::database::modules::ModuleScope;
use crate::typescript::rules::support::nodes::unparenthesized_type;

const FLAT_MAP: &str = "flatMap";
const ARRAY_MAKERS: [&str; 8] = ["map", "filter", FLAT_MAP, "flat", "concat", "split", "toSorted", "toReversed"];
const ARRAY_STATICS: [&str; 4] = ["from", "keys", "values", "entries"];
const SIZE_KEEPING: [&str; 7] = ["map", "filter", FLAT_MAP, "toSorted", "toReversed", "sort", "reverse"];
const VALUE_KEEPING: [&str; 6] = ["filter", "toSorted", "toReversed", "sort", "reverse", "slice"];
const EVIDENT_TYPES: [&str; 4] = ["Identifier", "MemberExpression", "CallExpression", "ArrayExpression"];
const ARRAY_TYPE_NAMES: [&str; 2] = ["Array", "ReadonlyArray"];
const SIZE_MEMBERS: [&str; 2] = ["length", "size"];
const MAX_SOURCES: usize = 6;
const EMPTY_CHECKS: [&str; 4] = ["isEmpty", "isNotEmpty", "isNonEmpty", "isEmptyArray"];
const QUERY_STEPS: [&str; 5] = ["selectFrom", "select", "from", "createQueryBuilder", "subQuery"];

/// What shows that a value is a list: nothing for a spread one, its form for a query value, its type for rows.
#[derive(Clone, Copy, PartialEq)]
pub enum Evidence {
    Spread,
    Value,
    Rows,
}

fn annotation_of<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let name = defs(scopes, identifier).into_iter().next()?.name;
    let annotation = unparenthesized_type(name.node("typeAnnotation").filter(|_| name.is("Identifier"))?.node("typeAnnotation")?);
    if annotation.is("TSTypeOperator") { annotation.node("typeAnnotation").map(unparenthesized_type) } else { Some(annotation) }
}

fn has_array_annotation<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> bool {
    let Some(annotation) = annotation_of(scopes, identifier) else { return false };
    let reference = annotation.node("typeName").filter(|_| annotation.is("TSTypeReference"));
    annotation.is("TSArrayType") || has(&ARRAY_TYPE_NAMES, reference.and_then(|reference| reference.name()).map(|name| name.into_owned()))
}

fn is_array_making(node: Option<Node>) -> bool {
    let Some(target) = node.map(unwrapped) else { return false };
    if target.is("ArrayExpression") {
        return target.list("elements").iter().flatten().any(|element| element.is("SpreadElement"));
    }
    let Some(callee) = target.node("callee").map(unwrapped).filter(|callee| target.is("CallExpression") && callee.is("MemberExpression")) else { return false };
    let owner = callee.node("object").map(unwrapped);
    let is_static = owner.is_some_and(|owner| owner.is("Identifier") && matches!(owner.name().as_deref(), Some("Array" | "Object")));
    has(if is_static { &ARRAY_STATICS } else { &ARRAY_MAKERS }, member_name(callee))
}

fn is_subquery<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    let target = unwrapped(node);
    if is_function_node(target) || target.is("TaggedTemplateExpression") {
        return true;
    }
    let value = if target.is("Identifier") { const_init(scopes, target).unwrap_or(target) } else { target };
    chain_steps(value).steps.iter().any(|step| has(&QUERY_STEPS, step.name.clone()) && copied_source(step.call).is_none())
}

/// `isRuntimeArray`: whether `node` holds an array whose length is only known at run time.
pub fn is_runtime_array<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>, evidence: Evidence) -> bool {
    let target = unwrapped(node);
    if is_subquery(scopes, target) || is_fixed_list(scopes, target) {
        return false;
    }
    if target.is("ArrayExpression") && !is_array_making(Some(target)) {
        return false;
    }
    if evidence != Evidence::Rows {
        return evidence == Evidence::Spread || EVIDENT_TYPES.contains(&target.kind());
    }
    if target.is("Identifier") {
        return has_array_annotation(scopes, target) || is_array_making(const_init(scopes, target));
    }
    is_array_making(Some(target))
}

fn copied_source(call: Node) -> Option<Node> {
    let callee = call.node("callee").map(unwrapped).filter(|callee| callee.is("MemberExpression") && member_name(*callee).as_deref() == Some("from"))?;
    callee.node("object").map(unwrapped).filter(|owner| owner.name().as_deref() == Some("Array"))?;
    call.nodes("arguments").first().copied().map(unwrapped).filter(|source| !source.is("ObjectExpression"))
}

pub fn same_size_source(node: Node) -> Option<Node> {
    source_kept_by(&SIZE_KEEPING, node)
}

pub fn same_values_source(node: Node) -> Option<Node> {
    source_kept_by(&VALUE_KEEPING, node)
}

fn source_kept_by<'s>(methods: &[&str], node: Node<'s>) -> Option<Node<'s>> {
    if node.is("CallExpression") {
        let callee = unwrapped(node.node("callee")?);
        return if callee.is("MemberExpression") && has(methods, member_name(callee)) { callee.node("object").map(unwrapped) } else { copied_source(node) };
    }
    if node.is("ArrayExpression") {
        let elements = node.list("elements");
        let spread = match elements.as_slice() {
            [Some(only)] if only.is("SpreadElement") => Some(*only),
            _ => None,
        };
        return spread.and_then(|spread| spread.node("argument")).map(unwrapped);
    }
    let callee = node.node("callee").filter(|callee| node.is("NewExpression") && callee.is("Identifier"))?;
    if callee.name().as_deref() != Some("Set") {
        return None;
    }
    node.nodes("arguments").first().copied().map(unwrapped)
}

fn sources_of<'s>(module: &ModuleScope<'_, '_, 's>, node: Node<'s>) -> Vec<String> {
    let mut pending = vec![unwrapped(node)];
    let mut at = 0;
    while at < pending.len() {
        let current = pending[at];
        at += 1;
        let next = match current.is("Identifier") {
            true if growths_of(module.scopes, current).is_empty() => const_init(module.scopes, current),
            true => None,
            false => same_size_source(current),
        };
        if let Some(next) = next.filter(|_| pending.len() < MAX_SOURCES) {
            pending.push(next);
        }
    }
    pending.into_iter().map(|current| module.source(current).to_string()).collect()
}

fn checks_size(module: &ModuleScope, function: Node, texts: &[String]) -> bool {
    let named = |node: Option<Node>| node.is_some_and(|node| texts.iter().any(|text| text == module.source(unwrapped(node))));
    let body = function.node("body").map(|body| body.descendants()).unwrap_or_default();
    body.into_iter().any(|child| {
        let sized = child.is("MemberExpression") && has(&SIZE_MEMBERS, member_name(child)) && named(child.node("object"));
        let arguments = child.nodes("arguments");
        let checked = child.is("CallExpression") && has(&EMPTY_CHECKS, call_name(child)) && arguments.len() == 1 && named(arguments.first().copied());
        sized || checked
    })
}

/// `isBounded`: the code around `call` checks the array's size or splits it into chunks first.
pub fn is_bounded<'s>(module: &ModuleScope<'_, '_, 's>, call: Node<'s>, array: Node<'s>) -> bool {
    let texts = sources_of(module, array);
    chunked_loop(module.scopes, call)
        || call
            .ancestors()
            .filter(|ancestor| is_function_node(*ancestor))
            .any(|function| checks_size(module, function, &texts) || chunked_callback(module.scopes, function) || is_limited_loader(module.scopes, function) || decorated(function))
}
