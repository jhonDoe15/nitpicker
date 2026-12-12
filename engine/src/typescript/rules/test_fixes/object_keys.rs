//! `collectObjectKeys` of `object-keys.mts`: the keys of an object constant, spreads of object constants followed,
//! and whether every spread led to an object constant.
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

pub fn collect_object_keys<'s>(
    scopes: &Scopes<'_, 's>,
    node: Option<Node<'s>>,
    key_name: impl Fn(Node<'s>) -> Option<String>,
) -> (HashSet<String>, bool) {
    let mut pending = vec![node];
    let mut seen: Vec<Node> = Vec::new();
    let mut keys = HashSet::new();
    let mut complete = true;
    let mut index = 0;
    while index < pending.len() {
        let current = pending[index];
        index += 1;
        let resolved = resolve_constant(scopes, current).filter(|resolved| resolved.is("ObjectExpression"));
        let Some(resolved) = resolved.filter(|resolved| !seen.contains(resolved)) else {
            complete = false;
            continue;
        };
        seen.push(resolved);
        for property in resolved.nodes("properties") {
            if property.is("SpreadElement") {
                pending.push(property.node("argument"));
            } else if let Some(name) = key_name(property) {
                keys.insert(name);
            }
        }
    }
    (keys, complete)
}
