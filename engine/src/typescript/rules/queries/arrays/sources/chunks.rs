//! `arrays/sources/chunks.mts`: the callbacks, loops and decorated methods that get one chunk of a list at a time.
use crate::typescript::rules::security_values::{
    call_name, defs, is_function_node, member_name, resolve_constant, static_key, unwrapped,
};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const ITERATING: [&str; 6] = ["map", "forEach", "flatMap", "reduce", "every", "some"];

const NO_LIMITS: [&str; 7] = [
    "undefined",
    "length",
    "size",
    "Infinity",
    "MAX_SAFE_INTEGER",
    "MAX_VALUE",
    "POSITIVE_INFINITY",
];

static CHUNK_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("(?i)chunk|batch|partition|paginat").expect("pattern"));

pub fn has(names: &[&str], name: Option<String>) -> bool {
    name.is_some_and(|name| names.contains(&name.as_str()))
}

/// `constInit`: what a `const` name is declared with.
pub fn const_init<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let definition = defs(scopes, identifier)
        .into_iter()
        .next()
        .filter(|definition| definition.kind == DefKind::Variable)?;
    let direct = definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    let constant = definition
        .node
        .parent()
        .and_then(|declaration| declaration.text("kind"))
        .as_deref()
        == Some("const");
    if direct && constant {
        definition.node.node("init").map(unwrapped)
    } else {
        None
    }
}

/// `compiledName`: the name in `(0, helpers.chunk)(ids)`, how compiled code calls an import; `helpers` for a
/// default export.
fn compiled_name(call: Node) -> Option<String> {
    let callee = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("SequenceExpression"))?;
    let last = callee
        .nodes("expressions")
        .last()
        .copied()
        .filter(|last| last.is("MemberExpression"))?;
    let name = member_name(last)?;
    if name == "default" {
        last.node("object")?.name().map(|name| name.into_owned())
    } else {
        Some(name)
    }
}

pub fn is_chunk_call(node: Option<Node>) -> bool {
    let target = node.map(unwrapped).filter(|target| target.is("CallExpression"));
    target.is_some_and(|target| {
        CHUNK_NAME.is_match(&call_name(target).or_else(|| compiled_name(target)).unwrap_or_default())
    })
}

fn is_chunk_list<'s>(scopes: &Scopes<'_, 's>, node: Option<Node<'s>>) -> bool {
    let Some(target) = node.map(unwrapped) else {
        return false;
    };
    is_chunk_call(Some(target)) || (target.is("Identifier") && is_chunk_call(const_init(scopes, target)))
}

/// `isChunkLoop`: a loop over the chunks of a list, also those a `const` holds.
pub fn is_chunk_loop<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    node.is("ForOfStatement") && is_chunk_list(scopes, node.node("right"))
}

/// `isLimit`: a number that keeps a list small, not `undefined`, `Infinity` or the size of a list.
pub fn is_limit(limit: Option<Node>) -> bool {
    let Some(target) = limit.map(unwrapped).filter(|target| !is_function_node(*target)) else {
        return false;
    };
    let named = |name: Option<String>| has(&NO_LIMITS, name);
    let nothing = named(
        target
            .name()
            .map(|name| name.into_owned())
            .filter(|_| target.is("Identifier")),
    ) || (target.is("Literal") && target.text("raw").as_deref() == Some("null"));
    !nothing
        && !target
            .descendants()
            .into_iter()
            .any(|child| child.is("MemberExpression") && named(member_name(child)))
}

/// `isLimitedLoader`: the batch function of a data loader with a `maxBatchSize`.
pub fn is_limited_loader<'s>(scopes: &Scopes<'_, 's>, batch: Node<'s>) -> bool {
    let Some(loader) = batch.parent().filter(|loader| loader.is("NewExpression")) else {
        return false;
    };
    let arguments = loader.nodes("arguments");
    if arguments.first() != Some(&batch) || !call_name(loader).is_some_and(|name| name.ends_with("DataLoader")) {
        return false;
    }
    let options = resolve_constant(scopes, arguments.get(1).copied())
        .map(unwrapped)
        .filter(|options| options.is("ObjectExpression"));
    let properties = options.map(|options| options.nodes("properties")).unwrap_or_default();
    properties.into_iter().any(|property| {
        property.is("Property")
            && static_key(property).as_deref() == Some("maxBatchSize")
            && is_limit(property.node("value"))
    })
}

pub fn chunked_callback<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> bool {
    let Some(call) = function
        .parent()
        .filter(|call| call.is("CallExpression") && call.nodes("arguments").contains(&function))
    else {
        return false;
    };
    if is_chunk_call(Some(call)) {
        return true;
    }
    let Some(callee) = call
        .node("callee")
        .map(unwrapped)
        .filter(|callee| callee.is("MemberExpression") && has(&ITERATING, member_name(*callee)))
    else {
        return false;
    };
    is_chunk_list(scopes, callee.node("object"))
}

pub fn chunked_loop<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> bool {
    node.ancestors().any(|ancestor| is_chunk_loop(scopes, ancestor))
}

fn decorator_name(decorator: Node) -> String {
    let Some(expression) = decorator.node("expression").map(unwrapped) else {
        return String::new();
    };
    let callee = if expression.is("CallExpression") {
        expression.node("callee").map(unwrapped)
    } else {
        Some(expression)
    };
    let name = callee.and_then(|callee| {
        if callee.is("MemberExpression") {
            member_name(callee)
        } else {
            callee.name().map(|name| name.into_owned())
        }
    });
    name.unwrap_or_default()
}

pub fn decorated(function: Node) -> bool {
    let method = function.parent().filter(|parent| parent.is("MethodDefinition"));
    method.is_some_and(|method| {
        method
            .nodes("decorators")
            .into_iter()
            .any(|decorator| CHUNK_NAME.is_match(&decorator_name(decorator)))
    })
}
