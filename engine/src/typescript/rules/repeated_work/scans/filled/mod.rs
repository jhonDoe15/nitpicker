//! `pairings/filled/`: a list that a loop over another one fills, and whether every pass adds its entry.
mod left_out;
mod walks;

use super::filtered::filtered_one_side;
use super::guards::lengths::{lengths_match, list_of};
use super::guards::unchanged::{may_change, only_reads};
use crate::typescript::rules::repeated_work::plain;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::value_collections::costly_forms::runs::method_call_on;
use left_out::keeps_every_element;
use oxc_semantic::SymbolId;
use walks::{Walk, walk_around};

/// The one `push` that fills a list, and the walk it is in.
#[derive(Clone, Copy)]
pub struct Filling<'s> {
    pub push: Node<'s>,
    pub walk: Walk<'s>,
}

/// `emptyDeclaration`: the declarator of a list that starts as `[]`.
fn empty_declaration<'s>(scopes: &Scopes<'_, 's>, list: SymbolId) -> Option<Node<'s>> {
    let definitions = scopes.defs(list);
    let [definition] = definitions.as_slice() else {
        return None;
    };
    let declarator = Some(definition.node).filter(|node| node.is("VariableDeclarator"))?;
    let init = plain(declarator.node("init")?);
    (init.is("ArrayExpression") && init.list("elements").is_empty()).then_some(declarator)
}

/// `startsEmpty`.
pub fn starts_empty(scopes: &Scopes, node: Node) -> bool {
    list_of(scopes, node).is_some_and(|list| empty_declaration(scopes, list).is_some())
}

fn pushed_once(used: Node) -> Option<Node> {
    let method = method_call_on(used).filter(|method| method.name.as_deref() == Some("push"))?;
    let given = method.call?.nodes("arguments");
    if matches!(given.as_slice(), [value] if !value.is("SpreadElement")) {
        method.call
    } else {
        None
    }
}

/// `solePush`: the only use of the list that does more than read it.
fn sole_push<'s>(scopes: &Scopes<'_, 's>, list: SymbolId) -> Option<Node<'s>> {
    let names: Vec<Node> = scopes.defs(list).iter().map(|definition| definition.name).collect();
    let used = scopes
        .references(list)
        .into_iter()
        .filter(|reference| !names.contains(&reference.identifier));
    let mut changes = used.filter(|reference| reference.write || !only_reads(reference.identifier));
    let change = changes.next().filter(|_| changes.next().is_none())?;
    pushed_once(change.identifier)
}

fn is_whole_walk(walk: Node, declarator: Node, at: Node) -> bool {
    let block = declarator.parent().and_then(|declaration| declaration.parent());
    let holder = walk
        .parent()
        .filter(|holder| holder.is("LabeledStatement"))
        .unwrap_or(walk);
    block.is_some_and(|block| {
        holder.parent() == Some(block) && at.start() >= walk.end() && at.ancestors().any(|outer| outer == block)
    })
}

fn filling<'s>(scopes: &Scopes<'_, 's>, list: Node<'s>, other: Node<'s>, at: Node<'s>) -> Option<Filling<'s>> {
    let list = list_of(scopes, list)?;
    let declarator = empty_declaration(scopes, list)?;
    let push = sole_push(scopes, list)?;
    let walk = walk_around(push)?;
    let walked = list_of(scopes, walk.list).filter(|walked| list_of(scopes, other) == Some(*walked))?;
    let steady = is_whole_walk(walk.node, declarator, at) && !may_change(scopes, [walked, walked], walk.node);
    steady.then_some(Filling { push, walk })
}

/// `filledFrom`: whether the list has an entry for each one of the other list, or fewer; nothing when no loop over the
/// other list fills it.
fn filled_from<'s>(scopes: &Scopes<'_, 's>, text: &str, [list, other]: [Node<'s>; 2], at: Node<'s>) -> Option<bool> {
    filling(scopes, list, other, at).map(|filling| keeps_every_element(scopes, text, filling, at))
}

/// `unevenSide`: the list of a pair that misses entries of the other one. `indexed` are the ones read by index.
pub fn uneven_side<'s>(
    scopes: &Scopes<'_, 's>,
    text: &str,
    [first, second]: [Node<'s>; 2],
    indexed: &[Node<'s>],
    at: Node<'s>,
) -> Option<Node<'s>> {
    let ways = [[first, second], [second, first]].into_iter();
    let known = ways
        .filter_map(|pair| filled_from(scopes, text, pair, at).map(|kept| (pair, kept)))
        .next();
    match known {
        Some((_, true)) => None,
        Some((pair, false)) => (!lengths_match(scopes, text, pair, &["===", ">="], at)).then_some(pair[0]),
        None if indexed.iter().any(|list| starts_empty(scopes, *list)) => None,
        None => filtered_one_side(scopes, text, first, second, at),
    }
}
