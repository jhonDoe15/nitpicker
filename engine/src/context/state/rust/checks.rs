use super::Lower;
use crate::context::state::facts::{Check, Value, opposite};
use tree_sitter::Node;

impl Lower<'_> {
    fn operand(&self, node: Node) -> Value {
        match self.value(node) {
            Value::Opaque | Value::Present => {
                let text = self.text(node).split_whitespace().collect::<Vec<_>>().join(" ");
                Value::Source { text }
            }
            known => known,
        }
    }

    fn whole(&self, node: Node, holds: bool) -> Vec<Check> {
        Check::of(self.operand(node), if holds { "holds" } else { "fails" }, None)
    }

    fn binary(&self, node: Node, holds: bool) -> Vec<Check> {
        let parts = ["left", "right", "operator"].map(|field| node.child_by_field_name(field));
        let [Some(left), Some(right), Some(operator)] = parts else {
            return self.whole(node, holds);
        };
        let operator = self.text(operator);
        if (operator == "&&" && holds) || (operator == "||" && !holds) {
            return [self.checks(left, holds), self.checks(right, holds)].concat();
        }
        let Some((_, reversed)) = opposite(operator) else {
            return self.whole(node, holds);
        };
        let operator = if holds { operator } else { reversed };
        Check::of(self.operand(left), operator, Some(self.operand(right)))
    }

    pub(super) fn checks(&self, node: Node, holds: bool) -> Vec<Check> {
        match node.kind() {
            "parenthesized_expression" => node
                .named_child(0)
                .map_or_else(Vec::new, |inner| self.checks(inner, holds)),
            "unary_expression" if self.text(node).starts_with('!') => node
                .named_child(0)
                .map_or_else(Vec::new, |inner| self.checks(inner, !holds)),
            "binary_expression" => self.binary(node, holds),
            _ => self.whole(node, holds),
        }
    }
}
