use super::Lower;
use crate::context::state::facts::{Check, Value};
use crate::engine::source::named_children;
use tree_sitter::Node;

const OPPOSITES: &[(&str, &str)] = &[("==", "!="), ("<", ">="), (">", "<="), ("<=", ">"), (">=", "<"), ("!=", "==")];

fn check(subject: Value, operator: impl Into<String>, other: Option<Value>) -> Vec<Check> {
    vec![Check { subject, operator: operator.into(), other }]
}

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
        check(self.operand(node), if holds { "holds" } else { "fails" }, None)
    }

    fn binary(&self, node: Node, holds: bool) -> Vec<Check> {
        let parts = ["left", "right", "operator"].map(|field| node.child_by_field_name(field));
        let [Some(left), Some(right), Some(operator)] = parts else { return self.whole(node, holds) };
        let operator = self.text(operator);
        if (operator == "&&" && holds) || (operator == "||" && !holds) {
            return [self.checks(left, holds), self.checks(right, holds)].concat();
        }
        let Some((_, opposite)) = OPPOSITES.iter().find(|(known, _)| *known == operator) else {
            return self.whole(node, holds);
        };
        let operator = if holds { operator } else { *opposite };
        check(self.operand(left), operator, Some(self.operand(right)))
    }

    pub(super) fn checks(&self, node: Node, holds: bool) -> Vec<Check> {
        let inner = node.named_child(0);
        match node.kind() {
            "parenthesized_expression" => inner.map_or_else(Vec::new, |inner| self.checks(inner, holds)),
            "unary_expression" if self.text(node).starts_with('!') => {
                let operand = node.child_by_field_name("operand");
                operand.map_or_else(Vec::new, |operand| self.checks(operand, !holds))
            }
            "binary_expression" => self.binary(node, holds),
            "instanceof_expression" => {
                let operator = if holds { "instanceof" } else { "not-instanceof" };
                let kind = node.child_by_field_name("right").map(|it| Value::Source { text: self.text(it).into() });
                let left = node.child_by_field_name("left").map_or(Value::Opaque, |it| self.operand(it));
                check(left, operator, kind)
            }
            "method_invocation" => {
                let name = node.child_by_field_name("name").map_or("", |it| self.text(it));
                let arguments = node.child_by_field_name("arguments").map(named_children).unwrap_or_default();
                match (node.child_by_field_name("object"), arguments.as_slice()) {
                    (Some(object), [] | [_]) => {
                        let operator = format!("{}call:{name}", if holds { "" } else { "not-" });
                        let other = arguments.first().map(|argument| self.operand(*argument));
                        check(self.operand(object), operator, other)
                    }
                    _ => self.whole(node, holds),
                }
            }
            _ => self.whole(node, holds),
        }
    }

    pub(super) fn case(&self, subject: Node, group: Node) -> Vec<Check> {
        let labels: Vec<Node> = named_children(group)
            .into_iter()
            .filter(|child| child.kind() == "switch_label")
            .flat_map(named_children)
            .collect();
        match labels.as_slice() {
            [label] => {
                let text = self.text(*label).to_string();
                let other = match self.value(*label) {
                    Value::Opaque => Value::Constant { text },
                    known => known,
                };
                let subject = subject.named_child(0).unwrap_or(subject);
                check(self.operand(subject), "==", Some(other))
            }
            _ => Vec::new(),
        }
    }
}
