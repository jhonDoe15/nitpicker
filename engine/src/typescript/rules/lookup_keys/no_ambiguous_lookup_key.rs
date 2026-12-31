//! `no-ambiguous-lookup-key`: a `Map`, `Set` or string-indexed record keyed by runtime strings joined with a
//! delimiter the parts can contain, or by an object part that prints as `[object Object]`.
use super::filled_keys::filled_without_joined_keys;
use super::key_shapes::composite_parts;
use super::part_types::{PartKind, has_string_index, part_kind, receiver_type_name};
use super::path_keys::is_path_key;
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::resolve_constant;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use regex::Regex;
use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::LazyLock;

const RULE: &str = "no-ambiguous-lookup-key";
const MAP_METHODS: [&str; 4] = ["set", "get", "has", "delete"];
const SET_METHODS: [&str; 3] = ["add", "has", "delete"];
const MAP_TYPES: [&str; 2] = ["Map", "WeakMap"];
const LOOKUP_METHODS: [&str; 3] = ["get", "has", "delete"];
const MIN_STRING_PARTS: usize = 2;
const MESSAGE: &str = "This key joins runtime values with a delimiter, so `\"a-b\"` and `\"c\"` collide with `\"a\"` and `\"b-c\"` \
                       (one entry overwrites or answers for another), and an object part becomes `[object Object]`. Key \
                       it with `JSON.stringify([a, b])`, a nested `Map`, or parts that are encoded so the delimiter cannot \
                       appear in them. Numbers, ids that cannot hold the delimiter and enum or literal-union parts are \
                       fine.";

static GENERATED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)Date\.now|Math\.random|randomUUID|randomBytes|nanoid|uuid").expect("pattern"));

struct Keys<'c, 'a, 's> {
    scopes: &'c Scopes<'a, 's>,
    types: &'c RefCell<Types>,
    text: &'c str,
}

impl<'s> Keys<'_, '_, 's> {
    fn is_keyed_call(&self, call: Node<'s>, method: &str) -> bool {
        let object = call.node("callee").and_then(|callee| callee.node("object"));
        let name = object.and_then(|object| receiver_type_name(&mut self.types.borrow_mut(), object));
        (name.as_deref().is_some_and(|name| MAP_TYPES.contains(&name)) && MAP_METHODS.contains(&method))
            || (name.as_deref() == Some("Set") && SET_METHODS.contains(&method))
    }

    fn is_foreign_lookup(&self, call: Node<'s>) -> bool {
        let Some(callee) = call.node("callee") else {
            return false;
        };
        let method = callee.node("property").and_then(|property| property.name());
        method.is_some_and(|method| LOOKUP_METHODS.contains(&method.as_ref()))
            && callee
                .node("object")
                .is_some_and(|object| filled_without_joined_keys(self.scopes, object))
    }

    /// The runtime parts of a key that joins them with a delimiter, unless they are generated.
    fn joined_parts(&self, key: Node<'s>) -> Option<Vec<Node<'s>>> {
        let source = resolve_constant(self.scopes, Some(key))?;
        if GENERATED.is_match(&self.text[source.start() as usize..source.end() as usize]) {
            return None;
        }
        composite_parts(self.scopes, key)
    }

    fn is_ambiguous(&self, parts: Vec<Node<'s>>) -> bool {
        let kinds: Vec<Option<PartKind>> = parts
            .into_iter()
            .map(|part| part_kind(&mut self.types.borrow_mut(), part))
            .collect();
        let strings = kinds.iter().filter(|kind| **kind == Some(PartKind::Text)).count();
        kinds.contains(&Some(PartKind::Object)) || strings >= MIN_STRING_PARTS
    }

    /// Whether the call or the assignment looks something up by the key.
    fn is_lookup(&self, node: Node<'s>, key: Node<'s>) -> bool {
        if let Some(method) = lookup_method(node) {
            let stored_path = || {
                node.node("callee")
                    .and_then(|callee| callee.node("object"))
                    .is_some_and(|object| is_path_key(self.scopes, object, key))
            };
            return self.is_keyed_call(node, &method) && !self.is_foreign_lookup(node) && !stored_path();
        }
        node.node("left")
            .and_then(|left| left.node("object"))
            .is_some_and(|object| has_string_index(&mut self.types.borrow_mut(), object))
    }

    /// The key of a lookup that can stand for two entries. Few keys join parts, so the compiler is asked about those
    /// alone.
    fn ambiguous_key(&self, node: Node<'s>) -> Option<Node<'s>> {
        let key = key_of(node)?;
        let parts = self.joined_parts(key)?;
        (self.is_lookup(node, key) && self.is_ambiguous(parts)).then_some(key)
    }
}

/// The name of the method a call may look something up with.
fn lookup_method(call: Node<'_>) -> Option<Cow<'_, str>> {
    let callee = call
        .node("callee")
        .filter(|callee| call.is("CallExpression") && callee.is("MemberExpression"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    property
        .name()
        .filter(|name| MAP_METHODS.contains(&name.as_ref()) || SET_METHODS.contains(&name.as_ref()))
}

/// The first argument of a call that may be a lookup, or what is written between the brackets of an assigned member.
fn key_of(node: Node<'_>) -> Option<Node<'_>> {
    if node.is("CallExpression") {
        lookup_method(node)?;
        let first = node.list("arguments").first().copied().flatten();
        return first.filter(|key| !key.is("SpreadElement"));
    }
    node.node("left")
        .filter(|left| node.is("AssignmentExpression") && left.is("MemberExpression") && left.flag("computed"))?
        .node("property")
}

pub fn check(context: &mut Context) {
    let (Some((view, scopes)), Some(types)) = (context.estree, context.types) else {
        return;
    };
    let keys = Keys {
        scopes,
        types,
        text: context.file.text,
    };
    let mut found = Vec::new();
    for node in view.nodes() {
        if let Some(key) = keys.ambiguous_key(node) {
            found.push(key);
        }
        if types.borrow().refused.is_some() {
            return;
        }
    }
    for key in found {
        context.report_range(RULE, key.start(), Some(key.end()), MESSAGE.to_string());
    }
}
