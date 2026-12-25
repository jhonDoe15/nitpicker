//! Whether a call's arguments are fixed values. Ported from `reuse/constant-arguments.mts`.
use super::kinds::global_name;
use crate::typescript::rules::patterns::syntax::resolve_constant;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const MAX_PARTS: usize = 50;

fn parts<'v>(node: Node<'v>) -> Vec<Option<Node<'v>>> {
    match node.kind() {
        "ArrayExpression" => node.list("elements"),
        "ObjectExpression" => node
            .nodes("properties")
            .into_iter()
            .map(|entry| {
                if entry.is("Property") && !entry.flag("computed") {
                    entry.node("value")
                } else {
                    None
                }
            })
            .collect(),
        "UnaryExpression" => vec![node.node("argument")],
        "TemplateLiteral" => node.nodes("expressions").into_iter().map(Some).collect(),
        _ => Vec::new(),
    }
}

fn leaf_constant(scopes: &Scopes, node: Node) -> bool {
    matches!(
        node.kind(),
        "Literal" | "TemplateLiteral" | "ArrayExpression" | "ObjectExpression" | "UnaryExpression"
    ) || global_name(scopes, node, "undefined")
}

pub fn constant_list<'v>(scopes: &Scopes<'_, 'v>, nodes: &[Option<Node<'v>>]) -> bool {
    let mut pending: Vec<Option<Node<'v>>> = nodes.to_vec();
    let mut index = 0;
    while index < pending.len() {
        let Some(current) = pending[index] else { return false };
        index += 1;
        let value = resolve_constant(scopes, current);
        if !leaf_constant(scopes, value) || pending.len() > MAX_PARTS {
            return false;
        }
        pending.extend(parts(value));
    }
    true
}

pub fn constant_arguments<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    constant_list(scopes, &node.list("arguments"))
}

pub fn uses_default_locale<'v>(scopes: &Scopes<'_, 'v>, node: Node<'v>) -> bool {
    let Some(locale) = node.list("arguments").into_iter().next().flatten() else {
        return true;
    };
    let value = resolve_constant(scopes, locale);
    global_name(scopes, value, "undefined") || (value.is("ArrayExpression") && value.list("elements").is_empty())
}
