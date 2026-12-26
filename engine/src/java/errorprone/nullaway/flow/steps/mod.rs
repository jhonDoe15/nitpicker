//! The value of one step, and what the store knows after it.
use super::super::{ABSENT, Flow, NONNULL, NULL, NULLABLE, map_method, strip};
use super::sides::{is_equality, target};
use super::store::{Store, least_upper, read, write};
use crate::engine::source::{children, named_children, parent};
use crate::java::flow::cfg::unwrap;
use crate::java::types::expr::Binding;
use crate::java::types::model::Type;
use tree_sitter::Node;

mod calls;

fn holds_null(label: Node) -> bool {
    let is_null = |part: &Node| part.kind() == "null_literal";
    let mut parts = named_children(label).into_iter();
    parts.any(|part| is_null(&part) || named_children(part).iter().any(is_null))
}

/// The labels of all cases of a `switch`.
fn labels(switch: Node) -> impl Iterator<Item = Node> {
    let cases = switch.child_by_field_name("body").map_or_default(named_children);
    let parts = cases.into_iter().flat_map(children);
    parts.filter(|part| part.kind() == "switch_label")
}

impl<'a, 't> Flow<'a, 't> {
    pub fn step(&mut self, node: Node<'t>, store: &mut Store) -> u8 {
        let value = self.step_value(node, store);
        // The loop reads the iterable once, before its first test: it is not null after the loop either.
        let iterated = parent(node)
            .filter(|holder| holder.kind() == "enhanced_for_statement")
            .and_then(|holder| holder.child_by_field_name("value"));
        if iterated.is_some_and(|iterated| iterated.id() == node.id()) {
            self.settle(store, node, NONNULL);
        }
        value
    }

    fn step_value(&mut self, node: Node<'t>, store: &mut Store) -> u8 {
        match node.kind() {
            "null_literal" => return NULL,
            "identifier" => return self.identifier(node, store),
            "field_access" => return self.field_value(node, store),
            "method_invocation" => return self.call(node, store),
            "assignment_expression" => return self.assignment(node, store),
            "variable_declarator" | "resource" => return self.declaration(node, store),
            "parenthesized_expression" => return self.value(unwrap(node)),
            "cast_expression" => return self.cast(node),
            "ternary_expression" => {
                let arms = ["consequence", "alternative"].map(|field| node.child_by_field_name(field));
                return self.joined(node, &arms.into_iter().flatten().collect::<Vec<_>>(), store);
            }
            "switch_expression" => {
                let results = self.cfg.results.get(&node.id()).cloned().unwrap_or_default();
                return self.joined(node, &results, store);
            }
            // A comparison used as a value: both outcomes meet again, and what each side was is then in the store.
            "binary_expression" if is_equality(node) => self.comparison(node, store),
            "enhanced_for_statement" => self.loop_start(node, store),
            "catch_formal_parameter" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let path = self.local(name);
                    write(store, path, NONNULL);
                }
            }
            "switch_label" => self.label(node, store),
            "array_access" => self.settle_field(node, "array", store),
            "lambda_expression"
            | "object_creation_expression"
            | "class_declaration"
            | "record_declaration"
            | "enum_declaration"
            | "interface_declaration" => self.remember(node, store),
            _ => {}
        }
        NONNULL
    }

    fn identifier(&mut self, node: Node, store: &Store) -> u8 {
        match self.context.resolver.binding(node, self.text(node)) {
            Some(Binding::Local(Some(Type::Primitive(_)))) => NONNULL,
            Some(Binding::Local(_)) if self.component(node) == Some(true) => self.known_or(store, node, NULLABLE),
            Some(Binding::Local(_)) => self.known_or(store, node, NONNULL),
            Some(Binding::Field(_, class, field)) if self.nullable_field(class, field) => {
                self.known_or(store, node, NULLABLE)
            }
            _ => NONNULL,
        }
    }

    fn field_value(&mut self, node: Node, store: &mut Store) -> u8 {
        let found = self.field(node);
        if !self.fixed(node, found) {
            self.settle_field(node, "object", store);
        }
        match found {
            Some((class, field, _)) if self.nullable_field(class, field) => self.known_or(store, node, NULLABLE),
            _ => NONNULL,
        }
    }

    /// The part of a node that it dereferences is not null after it.
    fn settle_field(&mut self, node: Node, field: &str, store: &mut Store) {
        if let Some(part) = node.child_by_field_name(field) {
            self.settle(store, part, NONNULL);
        }
    }

    fn assignment(&mut self, node: Node, store: &mut Store) -> u8 {
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
            return NONNULL;
        };
        let plain = node
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "=");
        let value = if plain { self.value(right) } else { NONNULL };
        match left.kind() {
            "identifier" => self.settle(store, left, value),
            "field_access" => {
                if !self.fixed(left, self.field(left)) {
                    self.settle_field(left, "object", store);
                }
                self.settle(store, left, value);
            }
            "array_access" => self.settle_field(left, "array", store),
            _ => {}
        }
        value
    }

    fn comparison(&mut self, node: Node, store: &mut Store) {
        let left = node.child_by_field_name("left");
        let right = node.child_by_field_name("right");
        for (side, other) in [(left, right), (right, left)] {
            let Some(side) = side else { continue };
            if other.is_some_and(|other| self.boxed(side) && self.primitive(other)) {
                continue;
            }
            let whole = unwrap(side);
            if let (Some(own), Some(path)) = (self.known(whole), self.path_of(target(whole))) {
                write(store, path, own);
            }
        }
    }

    fn declaration(&mut self, node: Node, store: &mut Store) -> u8 {
        let Some(name) = node.child_by_field_name("name") else {
            return NONNULL;
        };
        let Some(value) = node.child_by_field_name("value") else {
            self.local(name);
            return NONNULL;
        };
        let value = self.value(value);
        let path = self.local(name);
        write(store, path, value);
        value
    }

    fn loop_start(&mut self, node: Node, store: &mut Store) {
        self.settle_field(node, "value", store);
        let Some(name) = node.child_by_field_name("name") else {
            return;
        };
        let path = self.local(name);
        write(store, path, NONNULL);
        if let Some(base) = self.map_of_keys(node) {
            let path = self.path(format!("{base}.get[{}]", self.text(name)));
            write(store, path, NONNULL);
        }
    }

    /// The path of the map whose `keySet()` a loop goes through.
    fn map_of_keys(&mut self, node: Node) -> Option<String> {
        let resolver = self.context.resolver;
        let keys = strip(node.child_by_field_name("value")?);
        if keys.kind() != "method_invocation" {
            return None;
        }
        let call = resolver.resolve_call(keys)?;
        if !map_method(resolver, &call, "keySet", 0) {
            return None;
        }
        self.base(keys.child_by_field_name("object")?)
    }

    /// Past the `null` label of a `switch`, its other labels are reached only by a value.
    fn label(&mut self, node: Node, store: &mut Store) {
        let switch = std::iter::successors(parent(node), |above| parent(*above))
            .find(|parent| matches!(parent.kind(), "switch_expression" | "switch_statement"));
        let Some(switch) = switch else { return };
        if labels(switch).any(holds_null) && !holds_null(node) {
            self.settle_field(switch, "condition", store);
        }
    }

    fn cast(&self, node: Node) -> u8 {
        let primitive = node
            .child_by_field_name("type")
            .is_some_and(|kind| matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type"));
        match node.child_by_field_name("value") {
            Some(value) if !primitive => self.value(value),
            _ => NONNULL,
        }
    }

    /// The value of a conditional or a `switch` from its arms.
    fn joined(&mut self, node: Node, arms: &[Node], store: &Store) -> u8 {
        let joined = self.path(format!("(result {}", node.id()));
        match read(store, joined) {
            ABSENT => {
                let known = arms.iter().filter_map(|arm| self.known(*arm));
                known.reduce(least_upper).unwrap_or(NONNULL)
            }
            value => value,
        }
    }

    /// Keeps what is known where a lambda or a class starts.
    fn remember(&mut self, node: Node, store: &Store) {
        let known: Vec<(String, u8)> = self
            .paths
            .iter()
            .filter(|(name, _)| !name.contains('('))
            .map(|(name, path)| (name.clone(), read(store, *path)))
            .filter(|(_, value)| *value != ABSENT)
            .collect();
        self.inner.insert(node.id(), known);
    }
}
