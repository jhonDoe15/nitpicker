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
    fn is_keyed_call(&self, call: Node<'s>) -> bool {
        let Some(callee) = call.node("callee").filter(|callee| callee.is("MemberExpression")) else {
            return false;
        };
        let Some(method) = callee
            .node("property")
            .filter(|property| property.is("Identifier"))
            .and_then(|property| property.name())
        else {
            return false;
        };
        let Some(object) = callee.node("object") else {
            return false;
        };
        let name = receiver_type_name(&mut self.types.borrow_mut(), object);
        let method = method.as_ref();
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

    fn is_ambiguous(&self, key: Node<'s>) -> bool {
        let Some(source) = resolve_constant(self.scopes, Some(key)) else {
            return false;
        };
        if GENERATED.is_match(&self.text[source.start() as usize..source.end() as usize]) {
            return false;
        }
        let parts = composite_parts(self.scopes, key).unwrap_or_default();
        let kinds: Vec<Option<PartKind>> = parts
            .into_iter()
            .map(|part| part_kind(&mut self.types.borrow_mut(), part))
            .collect();
        let strings = kinds.iter().filter(|kind| **kind == Some(PartKind::Text)).count();
        kinds.contains(&Some(PartKind::Object)) || strings >= MIN_STRING_PARTS
    }

    fn key_of(&self, node: Node<'s>) -> Option<Node<'s>> {
        if node.is("CallExpression") {
            let key = node
                .list("arguments")
                .first()
                .copied()
                .flatten()
                .filter(|key| !key.is("SpreadElement"))?;
            let stored_path = || {
                node.node("callee")
                    .and_then(|callee| callee.node("object"))
                    .is_some_and(|object| is_path_key(self.scopes, object, key))
            };
            return (self.is_keyed_call(node) && !self.is_foreign_lookup(node) && !stored_path()).then_some(key);
        }
        let left = node
            .node("left")
            .filter(|left| node.is("AssignmentExpression") && left.is("MemberExpression") && left.flag("computed"))?;
        let indexed = left
            .node("object")
            .is_some_and(|object| has_string_index(&mut self.types.borrow_mut(), object));
        if indexed { left.node("property") } else { None }
    }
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
        if let Some(key) = keys.key_of(node).filter(|key| keys.is_ambiguous(*key)) {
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
