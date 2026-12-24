//! `arrays/sources/chunks.mts`: the callbacks, loops and decorated methods that get one chunk of a list at a time.
use crate::typescript::rules::security_values::{call_name, defs, is_function_node, member_name, unwrapped};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::LazyLock;

const ITERATING: [&str; 6] = ["map", "forEach", "flatMap", "reduce", "every", "some"];

static CHUNK_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)chunk|batch|partition|paginat").expect("pattern"));

pub fn has(names: &[&str], name: Option<String>) -> bool {
    name.is_some_and(|name| names.contains(&name.as_str()))
}

/// `constInit`: what a `const` name is declared with.
pub fn const_init<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Node<'s>> {
    let definition = defs(scopes, identifier).into_iter().next().filter(|definition| definition.kind == DefKind::Variable)?;
    let direct = definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    let constant = definition.node.parent().and_then(|declaration| declaration.text("kind")).as_deref() == Some("const");
    if direct && constant { definition.node.node("init").map(unwrapped) } else { None }
}

/// `compiledName`: the name in `(0, helpers.chunk)(ids)`, how compiled code calls an import; `helpers` for a
/// default export.
fn compiled_name(call: Node) -> Option<String> {
    let callee = call.node("callee").map(unwrapped).filter(|callee| callee.is("SequenceExpression"))?;
    let last = callee.nodes("expressions").last().copied().filter(|last| last.is("MemberExpression"))?;
    let name = member_name(last)?;
    if name == "default" { last.node("object")?.name().map(|name| name.into_owned()) } else { Some(name) }
}

pub fn is_chunk_call(node: Option<Node>) -> bool {
    let target = node.map(unwrapped).filter(|target| target.is("CallExpression"));
    target.is_some_and(|target| CHUNK_NAME.is_match(&call_name(target).or_else(|| compiled_name(target)).unwrap_or_default()))
}

pub fn chunked_callback<'s>(scopes: &Scopes<'_, 's>, function: Node<'s>) -> bool {
    let Some(call) = function.parent().filter(|call| call.is("CallExpression") && call.nodes("arguments").contains(&function)) else { return false };
    if is_chunk_call(Some(call)) {
        return true;
    }
    let Some(callee) = call.node("callee").map(unwrapped).filter(|callee| callee.is("MemberExpression") && has(&ITERATING, member_name(*callee))) else { return false };
    let Some(owner) = callee.node("object").map(unwrapped) else { return false };
    is_chunk_call(Some(owner)) || (owner.is("Identifier") && is_chunk_call(const_init(scopes, owner)))
}

pub fn chunked_loop(node: Node) -> bool {
    node.ancestors().any(|ancestor| ancestor.is("ForOfStatement") && is_chunk_call(ancestor.node("right")))
}

fn decorator_name(decorator: Node) -> String {
    let Some(expression) = decorator.node("expression").map(unwrapped) else { return String::new() };
    let callee = if expression.is("CallExpression") { expression.node("callee").map(unwrapped) } else { Some(expression) };
    let name = callee.and_then(|callee| if callee.is("MemberExpression") { member_name(callee) } else { callee.name().map(|name| name.into_owned()) });
    name.unwrap_or_default()
}

pub fn decorated(function: Node) -> bool {
    let method = function.parent().filter(|parent| parent.is("MethodDefinition"));
    method.is_some_and(|method| method.nodes("decorators").into_iter().any(|decorator| CHUNK_NAME.is_match(&decorator_name(decorator))))
}
