//! What a test tells each side: the store when it holds and when it does not.
use super::super::whole_array;
use super::super::{Flow, NONNULL, NULL, NULLABLE, boolean_constant, contracts, map_method, modelled, models};
use super::store::{Store, greatest_lower, write};
use crate::java::flow::cfg::unwrap;
use crate::java::types::expr::Call;
use tree_sitter::Node;

/// The variable an assignment writes, or the expression itself.
pub fn target(whole: Node) -> Node {
    if whole.kind() == "assignment_expression" {
        whole.child_by_field_name("left").unwrap_or(whole)
    } else {
        whole
    }
}

pub fn is_equality(test: Node) -> bool {
    test.child_by_field_name("operator")
        .is_some_and(|operator| matches!(operator.kind(), "==" | "!="))
}

impl<'a, 't> Flow<'a, 't> {
    pub fn sides(&mut self, test: Node<'t>, store: &Store) -> (Store, Store) {
        let (mut holds, mut fails) = (store.clone(), store.clone());
        match test.kind() {
            "binary_expression" if is_equality(test) => self.compared_sides(test, &mut holds, &mut fails),
            "instanceof_expression" => {
                if let Some(left) = test.child_by_field_name("left") {
                    self.settle(&mut holds, left, NONNULL);
                }
            }
            "method_invocation" => return self.called_sides(test, store),
            _ => {}
        }
        (holds, fails)
    }

    fn compared_sides(&mut self, test: Node<'t>, holds: &mut Store, fails: &mut Store) {
        let (Some(left), Some(right)) = (test.child_by_field_name("left"), test.child_by_field_name("right")) else {
            return;
        };
        let (left_value, right_value) = (self.value(left), self.value(right));
        let is_same = test
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "==");
        let (same, other) = if is_same { (holds, fails) } else { (fails, holds) };
        let unequal = |value: u8| if value == NULL { NONNULL } else { NULLABLE };
        for (side, other_side, own, opposite) in [
            (left, right, left_value, right_value),
            (right, left, right_value, left_value),
        ] {
            // A boxed value compared with a primitive is unboxed first: the comparison says nothing about it.
            if self.boxed(side) && self.primitive(other_side) {
                continue;
            }
            if let Some(path) = self.path_of(target(unwrap(side))) {
                write(same, path, greatest_lower(left_value, right_value));
                write(other, path, greatest_lower(own, unequal(opposite)));
            }
        }
    }

    fn called_sides(&mut self, test: Node<'t>, store: &Store) -> (Store, Store) {
        let resolver = self.context.resolver;
        let Some(call) = resolver.resolve_call(test) else {
            return (store.clone(), store.clone());
        };
        let arguments = Self::arguments(test);
        let (mut holds, mut fails) = match self.carried(&call, &arguments) {
            Some(last) => self.sides(last, store),
            None => (store.clone(), store.clone()),
        };
        self.settle_modelled(&mut fails, models::NULL_IMPLIES_TRUE_PARAMETERS, &call, &arguments);
        self.settle_modelled(&mut holds, models::NULL_IMPLIES_FALSE_PARAMETERS, &call, &arguments);
        for (target, side) in self.contract_updates(&call, &arguments) {
            match side {
                contracts::Side::Then => self.settle(&mut holds, target, NONNULL),
                contracts::Side::Else => self.settle(&mut fails, target, NONNULL),
                contracts::Side::Both => {}
            }
        }
        if map_method(resolver, &call, "containsKey", 1)
            && let [key] = arguments[..]
            && let Some(path) = self.map_path(test, key)
        {
            write(&mut holds, path, NONNULL);
        }
        (holds, fails)
    }

    /// The arguments a table names for the called method are not null in this store.
    pub fn settle_modelled(&mut self, store: &mut Store, table: &[models::Model], call: &Call, arguments: &[Node<'t>]) {
        for position in modelled(self.context.resolver, table, call) {
            if let Some(argument) = arguments.get(position) {
                self.settle(store, *argument, NONNULL);
            }
        }
    }

    /// The last argument whose then and else stores a boolean call keeps as its own, as the Checker Framework's
    /// flow passes a test's two stores on to the next step: none when the varargs array is built for the call.
    pub fn carried(&self, call: &Call, arguments: &[Node<'t>]) -> Option<Node<'t>> {
        if call.method.returns.name() != "boolean" {
            return None;
        }
        let context = self.context;
        let whole = || arguments.last().is_some_and(|last| whole_array(context, call, *last));
        if contracts::packed(call, arguments.len(), whole) {
            return None;
        }
        let last = unwrap(*arguments.last()?);
        let test = match last.kind() {
            "binary_expression" => is_equality(last),
            kind => matches!(kind, "instanceof_expression" | "method_invocation"),
        };
        test.then_some(last)
    }

    /// The arguments a contract clause fixes to non-null, with the side where it does; a cast has no access path.
    pub fn contract_updates(&self, call: &Call, arguments: &[Node<'t>]) -> Vec<(Node<'t>, contracts::Side)> {
        let context = self.context;
        let whole = || arguments.last().is_some_and(|last| whole_array(context, call, *last));
        let found = contracts::updates(
            call,
            arguments,
            whole,
            |node| boolean_constant(context, node),
            |node| self.value(unwrap(node)),
        );
        found
            .into_iter()
            .map(|(target, side)| (unwrap(target), side))
            .filter(|(target, _)| target.kind() != "cast_expression")
            .collect()
    }
}
