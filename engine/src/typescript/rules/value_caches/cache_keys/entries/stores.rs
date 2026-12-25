//! `cache-calls.mts`: the calls that store a value under a key, and the calls that read it back.
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const READERS: &[&str] = &["get", "has"];
const SETTERS: &[&str] = &["set"];

/// `StoreCall`: the parts of the key, the value and the calls that read the same key.
pub struct Store<'v> {
    pub setter: Node<'v>,
    pub keys: Vec<Node<'v>>,
    pub value: Node<'v>,
    pub readers: Vec<Node<'v>>,
}

/// The name of the method that a plain member call calls.
pub fn method_name(call: Node) -> Option<String> {
    let callee = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    property.name().map(|name| name.to_string())
}

fn argument<'v>(call: Node<'v>, position: usize) -> Option<Node<'v>> {
    call.list("arguments").get(position).copied().flatten()
}

fn calls_with<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId, methods: &[&str], position: usize) -> Vec<Node<'v>> {
    scopes
        .references(symbol)
        .into_iter()
        .filter_map(|reference| {
            let call = reference.identifier.parent().filter(|call| call.is("CallExpression"))?;
            let is_key = argument(call, position) == Some(reference.identifier);
            (is_key && methods.contains(&method_name(call)?.as_str())).then_some(call)
        })
        .collect()
}

fn source<'t>(text: &'t str, node: Node) -> Option<&'t str> {
    text.get(node.start() as usize..node.end() as usize)
}

/// The source text of the object a method is called on.
pub fn receiver_text<'t>(text: &'t str, call: Node) -> Option<&'t str> {
    source(
        text,
        call.node("callee")
            .filter(|callee| callee.is("MemberExpression"))?
            .node("object")?,
    )
}

fn key_pair<'t>(text: &'t str, call: Node) -> Option<(&'t str, &'t str)> {
    Some((source(text, argument(call, 0)?)?, source(text, argument(call, 1)?)?))
}

fn store_of<'v>(text: &str, setter: Node<'v>, known: &[Node<'v>], position: usize) -> Option<Store<'v>> {
    let receiver = receiver_text(text, setter);
    let readers: Vec<Node> = known
        .iter()
        .copied()
        .filter(|read| receiver_text(text, *read) == receiver)
        .collect();
    let (first, second) = (argument(setter, 0)?, argument(setter, 1)?);
    let pair = key_pair(text, setter);
    let paired: Vec<Node> = readers
        .iter()
        .copied()
        .filter(|read| key_pair(text, *read) == pair)
        .collect();
    if let Some(value) = argument(setter, 2).filter(|_| !paired.is_empty()) {
        return Some(Store {
            setter,
            keys: vec![first, second],
            value,
            readers: paired,
        });
    }
    (position == 0 && !readers.is_empty()).then(|| Store {
        setter,
        keys: vec![first],
        value: second,
        readers,
    })
}

/// `storesUnder`: the stores whose key is the variable, alone or as one of two arguments.
pub fn stores_under<'v>(scopes: &Scopes<'_, 'v>, text: &str, key: SymbolId) -> Vec<Store<'v>> {
    let mut found = Vec::new();
    for position in [0, 1] {
        let readers = calls_with(scopes, key, READERS, position);
        found.extend(
            calls_with(scopes, key, SETTERS, position)
                .into_iter()
                .filter_map(|setter| store_of(text, setter, &readers, position)),
        );
    }
    found
}
