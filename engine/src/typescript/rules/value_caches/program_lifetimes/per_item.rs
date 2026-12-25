//! `no-per-item-cache-growth`: a long-lived map that gets one entry per loop item and never lets it go. Ported from
//! `no-per-item-cache-growth.mts`.
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::nodes::name_of;
use crate::typescript::rules::support::scope::{ScopeKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::collections::{HashMap, HashSet};

const RULE: &str = "no-per-item-cache-growth";
const MESSAGE: &str = "This adds one entry per loop item to a map that outlives the loop, reads it back only for the same item and never removes it, so memory grows with the number of items instead of staying at the size of one. It matters when the loop is long and the cached value is large. Keep the value in a local of the loop body, or delete the entry once the item is done.";

struct Cache<'s> {
    uses: Vec<Node<'s>>,
    writes: usize,
}

type Fields<'s> = HashMap<u32, HashMap<String, Vec<Node<'s>>>>;

fn is_new_map(node: Option<Node>) -> bool {
    node.is_some_and(|node| {
        node.is("NewExpression")
            && matches!(name_of(node.node("callee")).as_deref(), Some("Map" | "WeakMap"))
            && node.list("arguments").is_empty()
    })
}

fn member_use(node: Node) -> Option<Node> {
    node.parent()
        .filter(|parent| parent.is("MemberExpression") && parent.node("object") == Some(node))
}

fn private_map_declarator<'s>(scopes: &Scopes<'_, 's>, variable: oxc_semantic::SymbolId) -> Option<Node<'s>> {
    let definitions = scopes.defs(variable);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let declarator = Some(definition.node).filter(|node| node.is("VariableDeclarator"))?;
    let exported = declarator
        .parent()
        .and_then(|declaration| declaration.parent())
        .is_some_and(|outer| outer.is("ExportNamedDeclaration"));
    (!exported && is_new_map(declarator.node("init"))).then_some(declarator)
}

fn module_cache<'s>(scopes: &Scopes<'_, 's>, node: Node<'s>) -> Option<Cache<'s>> {
    let variable = variable_of(scopes, node)?;
    let (kind, _) = scopes.scope_of(variable)?;
    if !matches!(kind, ScopeKind::Module | ScopeKind::Global) {
        return None;
    }
    let declarator = private_map_declarator(scopes, variable)?;
    let id = declarator.node("id");
    let reads: Vec<_> = scopes
        .references_with_types(variable)
        .into_iter()
        .filter(|reference| Some(reference.identifier) != id)
        .collect();
    Some(Cache {
        uses: reads
            .iter()
            .filter_map(|reference| member_use(reference.identifier))
            .collect(),
        writes: reads
            .iter()
            .filter(|reference| reference.write || member_use(reference.identifier).is_none())
            .count(),
    })
}

fn this_members<'a, 's>(owner: Node<'s>, fields: &'a mut Fields<'s>) -> &'a HashMap<String, Vec<Node<'s>>> {
    fields.entry(owner.index).or_insert_with(|| {
        let mut by_name: HashMap<String, Vec<Node>> = HashMap::new();
        for node in std::iter::once(owner).chain(owner.subtree()) {
            let this_member =
                node.is("MemberExpression") && node.node("object").is_some_and(|object| object.is("ThisExpression"));
            if let Some(name) = this_member.then(|| name_of(node.node("property"))).flatten() {
                by_name.entry(name).or_default().push(node);
            }
        }
        by_name
    })
}

fn declares_map_field(owner: Node, name: &Option<String>) -> bool {
    let field = owner
        .nodes("body")
        .into_iter()
        .find(|element| element.is("PropertyDefinition") && &name_of(element.node("key")) == name);
    field.is_some_and(|field| is_new_map(field.node("value")))
}

fn field_cache<'s>(member: Node<'s>, fields: &mut Fields<'s>) -> Option<Cache<'s>> {
    let name = name_of(member.node("property"));
    let owner = member.ancestors().find(|ancestor| ancestor.is("ClassBody"))?;
    if !declares_map_field(owner, &name) {
        return None;
    }
    let accesses = this_members(owner, fields)
        .get(name.as_deref().unwrap_or(""))
        .cloned()
        .unwrap_or_default();
    Some(Cache {
        uses: accesses.iter().filter_map(|access| member_use(*access)).collect(),
        writes: accesses.iter().filter(|access| member_use(**access).is_none()).count(),
    })
}

fn cache_of<'s>(scopes: &Scopes<'_, 's>, target: Node<'s>, fields: &mut Fields<'s>) -> Option<Cache<'s>> {
    if target.is("Identifier") {
        return module_cache(scopes, target);
    }
    let on_this =
        target.is("MemberExpression") && target.node("object").is_some_and(|object| object.is("ThisExpression"));
    if on_this { field_cache(target, fields) } else { None }
}

fn enclosing_loop(node: Node) -> Option<Node> {
    for ancestor in node.ancestors() {
        if matches!(
            ancestor.kind(),
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
        ) {
            return None;
        }
        if matches!(ancestor.kind(), "ForOfStatement" | "ForInStatement") {
            return Some(ancestor);
        }
    }
    None
}

fn reads_loop_item(key: Node, loop_node: Node) -> bool {
    let left = loop_node.node("left");
    let names: HashSet<String> = left
        .into_iter()
        .flat_map(|left| std::iter::once(left).chain(left.subtree()))
        .filter(|node| node.is("Identifier"))
        .filter_map(|node| name_of(Some(node)))
        .collect();
    std::iter::once(key)
        .chain(key.subtree())
        .any(|node| node.is("Identifier") && name_of(Some(node)).is_some_and(|name| names.contains(&name)))
}

fn reads_back(text: &str, cache: &Cache, call: Node, key: Node) -> bool {
    let wanted = &text[key.start() as usize..key.end() as usize];
    cache.uses.iter().any(|used| {
        let Some(read) = used.parent().filter(|read| read.is("CallExpression")) else {
            return false;
        };
        let first = read.list("arguments").first().copied().flatten();
        name_of(used.node("property")).as_deref() == Some("get")
            && read.start() > call.end()
            && first.is_some_and(|first| &text[first.start() as usize..first.end() as usize] == wanted)
    })
}

fn grows<'s>(context: &Context, scopes: &Scopes<'_, 's>, call: Node<'s>, fields: &mut Fields<'s>) -> bool {
    let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
        return false;
    };
    let Some(Some(key)) = call.list("arguments").first().copied() else {
        return false;
    };
    if name_of(callee.node("property")).as_deref() != Some("set") {
        return false;
    }
    let Some(loop_node) = enclosing_loop(call) else {
        return false;
    };
    let Some(cache) = callee
        .node("object")
        .and_then(|object| cache_of(scopes, object, fields))
    else {
        return false;
    };
    let (Some(body), Some(right)) = (loop_node.node("body"), loop_node.node("right")) else {
        return false;
    };
    cache.writes == 0
        && !right.is("ArrayExpression")
        && reads_loop_item(key, loop_node)
        && reads_back(context.file.text, &cache, call, key)
        && cache.uses.iter().all(|used| {
            body.contains(*used) && !matches!(name_of(used.node("property")).as_deref(), Some("delete" | "clear"))
        })
}

pub fn no_per_item_cache_growth(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut fields: Fields = HashMap::new();
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        if grows(context, scopes, call, &mut fields) {
            found.push(call);
        }
    }
    for call in found {
        context.report_range(RULE, call.start(), Some(call.end()), MESSAGE.to_string());
    }
}
