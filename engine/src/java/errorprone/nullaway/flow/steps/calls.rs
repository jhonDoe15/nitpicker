//! What a call returns, and what the store knows after it.
use super::super::super::{
    ABSENT, Flow, NONNULL, NULLABLE, annotated, contracts, has_model, map_fills, map_method, modelled, models,
    nullable_model, partitions, promises_value,
};
use super::super::store::{Store, join, read, write};
use crate::java::types::expr::{Call, Receiver};
use crate::java::types::model::flag;
use tree_sitter::Node;

impl<'a, 't> Flow<'a, 't> {
    pub fn call(&mut self, node: Node<'t>, store: &mut Store) -> u8 {
        let resolver = self.context.resolver;
        let found = resolver.resolve_call(node);
        if !self.has_no_object(node, found.as_ref()) {
            self.settle_field(node, "object", store);
        }
        let Some(call) = found else { return NONNULL };
        let arguments = Self::arguments(node);
        self.settle_modelled(store, models::FAIL_IF_NULL_PARAMETERS, &call, &arguments);
        for (target, side) in self.contract_updates(&call, &arguments) {
            if side == contracts::Side::Both {
                self.settle(store, target, NONNULL);
            }
        }
        if self.carried(&call, &arguments).is_some() {
            let (holds, fails) = self.sides(node, &store.clone());
            let mut merged = Some(holds);
            join(&mut merged, &fails);
            *store = merged.unwrap_or_default();
        }
        self.fill_map(node, &call, &arguments, store);
        self.fill_by_helper(node, &call, &arguments, store);
        if map_method(resolver, &call, "remove", 1)
            && let [key] = arguments[..]
        {
            return self.removed(node, key, store);
        }
        self.call_value(node, &call, &arguments, store)
    }

    /// Whether a call is made on no object: a static method, or one of the class itself.
    fn has_no_object(&self, node: Node, found: Option<&Call>) -> bool {
        match (found, node.child_by_field_name("object")) {
            (Some(call), _) => call.method.is_static,
            (None, Some(object)) => {
                matches!(self.context.resolver.receiver(object), Some(Receiver::Static(_)) | None)
            }
            (None, None) => true,
        }
    }

    /// What `put`, `putIfAbsent` and `computeIfAbsent` leave under their key.
    fn fill_map(&mut self, node: Node, call: &Call, arguments: &[Node], store: &mut Store) {
        let resolver = self.context.resolver;
        let [key, value] = arguments else { return };
        let is_put = map_method(resolver, call, "put", 2) || map_method(resolver, call, "putIfAbsent", 2);
        let value = if is_put {
            self.value(*value)
        } else if map_method(resolver, call, "computeIfAbsent", 2) {
            NONNULL
        } else {
            return;
        };
        if let Some(path) = self.map_path(node, *key) {
            write(store, path, value);
        }
    }

    fn fill_by_helper(&mut self, node: Node, call: &Call, arguments: &[Node], store: &mut Store) {
        let Some((class, field)) = map_fills::helper_fills(self.context, node, call) else {
            return;
        };
        let [argument] = arguments else { return };
        let Some(key) = self.key(*argument) else { return };
        let base = if field.flags & flag::STATIC != 0 {
            format!("{class}.{}", field.name)
        } else {
            format!("this.{}", field.name)
        };
        let path = self.path(format!("{base}.get[{key}]"));
        write(store, path, NONNULL);
    }

    fn removed(&mut self, node: Node, key: Node, store: &mut Store) -> u8 {
        let Some(path) = self.map_path(node, key) else {
            return NULLABLE;
        };
        let known = read(store, path);
        write(store, path, NULLABLE);
        if known == ABSENT { NULLABLE } else { known }
    }

    fn call_value(&mut self, node: Node<'t>, call: &Call, arguments: &[Node<'t>], store: &Store) -> u8 {
        let context = self.context;
        let resolver = context.resolver;
        let depends = modelled(resolver, models::NULL_IMPLIES_NULL_PARAMETERS, call);
        let loose = !annotated(context, &call.declaring);
        let may_be_null = if depends.is_empty() {
            !has_model(resolver, models::NONNULL_RETURNS, call, loose)
                && !self.is_filled_read(node, call)
                && (nullable_model(resolver, call, loose)
                    || !loose
                        && call.method.flags & flag::NULLABLE != 0
                        && !promises_value(context, call, arguments, |argument| self.value(argument) == NONNULL))
        } else {
            let mut passed = depends.iter().filter_map(|position| arguments.get(*position));
            passed.any(|argument| self.value(*argument) != NONNULL)
        };
        if may_be_null {
            self.known_or(store, node, NULLABLE)
        } else {
            NONNULL
        }
    }

    /// `map.get(key)` where the code around it put a value under every key.
    fn is_filled_read(&self, node: Node<'t>, call: &Call) -> bool {
        map_method(self.context.resolver, call, "get", 1)
            && (map_fills::filled_for_every_key(self.context, node) || partitions::holds_both_keys(self.context, node))
    }
}
