//! `growing-copies/copy-sites.mts`: a map, set or byte buffer copied again on every pass to add one entry.
use super::kept::{is_foreign_buffer, reads_until_enough};
use super::{assigned_from, grows_every_pass, repeated_region};
use crate::typescript::rules::repeated_runs::member_name;
use crate::typescript::rules::repeated_work::text_of;
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::runs::method_call_on;

const ADDING: &[&str] = &["add", "delete", "set"];
const CHAINED: &[&str] = &["add", "set"];

fn chained_write(copy: Node) -> Option<Node> {
    let method = method_call_on(copy)?;
    let chained = method.name.as_deref().is_some_and(|name| CHAINED.contains(&name));
    method.call.filter(|_| chained).and_then(assigned_from)
}

fn local_write<'v>(scopes: &Scopes<'_, 'v>, copy: Node<'v>) -> Option<Node<'v>> {
    let declarator = copy.parent().filter(|declarator| declarator.is("VariableDeclarator"))?;
    let id = declarator.node("id").filter(|id| id.is("Identifier"))?;
    let symbol = scopes.variable_named(id)?;
    let mut writes = Vec::new();
    let mut grows = false;
    for reference in scopes.references(symbol) {
        let identifier = reference.identifier;
        if identifier == id {
            continue;
        }
        if let Some(write) = assigned_from(identifier) {
            writes.push(write);
            continue;
        }
        let method = method_call_on(identifier)?;
        grows |= method.call.is_some() && method.name.as_deref().is_some_and(|name| CHAINED.contains(&name));
        if method.call.is_none() || !method.name.as_deref().is_some_and(|name| ADDING.contains(&name)) {
            return None;
        }
    }
    match writes.as_slice() {
        [only] if grows => Some(*only),
        _ => None,
    }
}

/// `collectionCopy`: the name of the collection and how it is copied.
pub fn collection_copy<'v>(module: &Module<'_, '_, 'v>, text: &str, copy: Node<'v>) -> Option<(String, String)> {
    let callee = copy.node("callee").filter(|callee| callee.is("Identifier"))?.name()?;
    let arguments = copy.nodes("arguments");
    let [source] = arguments.as_slice() else { return None };
    if callee != "Map" && callee != "Set" {
        return None;
    }
    let site = chained_write(copy).or_else(|| local_write(module, copy))?;
    let name = text_of(text, *source);
    let grows = site.node("left").is_some_and(|left| text_of(text, left) == name)
        && grows_every_pass(module, text, site, false);
    grows.then(|| (name.to_string(), format!("new {callee}")))
}

/// `joinedBytes`: the buffer that `Buffer.concat` joins to itself for every chunk.
pub fn joined_bytes<'v>(module: &Module<'_, '_, 'v>, text: &str, call: Node<'v>) -> Option<String> {
    let callee = call
        .node("callee")
        .filter(|callee| member_name(*callee).as_deref() == Some("concat"))?;
    let buffer = callee
        .node("object")
        .filter(|object| object.is("Identifier") && object.name().as_deref() == Some("Buffer"))?;
    let parts = call
        .nodes("arguments")
        .first()
        .copied()
        .filter(|parts| parts.is("ArrayExpression"))?;
    let site = assigned_from(call)?;
    let name = text_of(text, site.node("left")?);
    let keeps = parts
        .list("elements")
        .into_iter()
        .flatten()
        .any(|part| text_of(text, part) == name);
    if !keeps || is_foreign_buffer(module, buffer) {
        return None;
    }
    let region = repeated_region(site, true)?;
    (!reads_until_enough(text, region, site) && grows_every_pass(module, text, site, true)).then(|| name.to_string())
}

/// `propertyConcat` without its array test: `this.items = this.items.concat(more)` on every pass.
pub fn property_concat<'v>(module: &Module<'_, '_, 'v>, text: &str, site: Node<'v>) -> Option<Node<'v>> {
    let left = site.node("left").filter(|left| left.is("MemberExpression"))?;
    let right = site.node("right").filter(|right| right.is("CallExpression"))?;
    let callee = right
        .node("callee")
        .filter(|callee| member_name(*callee).as_deref() == Some("concat"))?;
    let same = callee
        .node("object")
        .is_some_and(|object| text_of(text, object) == text_of(text, left));
    let plain = site.text("operator").as_deref() == Some("=");
    (plain && same && grows_every_pass(module, text, site, false)).then_some(left)
}

/// `fieldStart`: what the class field that `this.name` stands for starts with.
pub fn field_start(member: Node) -> Option<Node> {
    let name =
        member_name(member).filter(|_| member.node("object").is_some_and(|object| object.is("ThisExpression")))?;
    let owner = member.ancestors().find(|node| node.is("ClassBody"))?;
    let field = owner.nodes("body").into_iter().find(|element| {
        let key = element
            .node("key")
            .filter(|key| element.is("PropertyDefinition") && key.is("Identifier"));
        key.and_then(|key| key.name()).as_deref() == Some(name.as_str())
    })?;
    field.node("value")
}
