use super::Lower;
use crate::context::state::facts::{Check, Value};
use crate::typescript::rules::support::view::Node;

const OPPOSITES: &[(&str, &str)] = &[("==", "!="), ("<", ">="), (">", "<="), ("<=", ">"), (">=", "<"), ("!=", "==")];

fn check(subject: Value, operator: impl Into<String>, other: Option<Value>) -> Vec<Check> {
    vec![Check { subject, operator: operator.into(), other }]
}

impl Lower<'_> {
    fn operand(&self, node: Node) -> Value {
        match self.value(node) {
            Value::Opaque | Value::Present => {
                let text = self.source(node).split_whitespace().collect::<Vec<_>>().join(" ");
                Value::Source { text }
            }
            known => known,
        }
    }

    fn whole(&self, node: Node, holds: bool) -> Vec<Check> {
        check(self.operand(node), if holds { "holds" } else { "fails" }, None)
    }

    fn binary(&self, node: Node, holds: bool) -> Vec<Check> {
        let parts = (node.node("left"), node.node("right"), node.text("operator"));
        let (Some(left), Some(right), Some(operator)) = parts else { return self.whole(node, holds) };
        if operator == "instanceof" {
            let operator = if holds { "instanceof" } else { "not-instanceof" };
            let kind = Value::Source { text: self.source(right).to_string() };
            return check(self.operand(left), operator, Some(kind));
        }
        let loose = if operator.len() == 3 { &operator[..2] } else { &operator };
        let Some((known, opposite)) = OPPOSITES.iter().find(|(known, _)| *known == loose) else {
            return self.whole(node, holds);
        };
        let operator = if holds { *known } else { *opposite };
        check(self.operand(left), operator, Some(self.operand(right)))
    }

    pub(super) fn checks(&self, node: Node, holds: bool) -> Vec<Check> {
        match node.kind() {
            "ParenthesizedExpression" => {
                node.node("expression").map_or_else(Vec::new, |inner| self.checks(inner, holds))
            }
            "UnaryExpression" if node.text("operator").is_some_and(|it| it == "!") => {
                node.node("argument").map_or_else(Vec::new, |inner| self.checks(inner, !holds))
            }
            "LogicalExpression" => {
                let both = node.text("operator").is_some_and(|it| (it == "&&" && holds) || (it == "||" && !holds));
                match (node.node("left"), node.node("right")) {
                    (Some(left), Some(right)) if both => {
                        [self.checks(left, holds), self.checks(right, holds)].concat()
                    }
                    _ => self.whole(node, holds),
                }
            }
            "BinaryExpression" => self.binary(node, holds),
            _ => self.whole(node, holds),
        }
    }

    pub(super) fn case(&self, subject: Node, test: Node) -> Vec<Check> {
        check(self.operand(subject), "==", Some(self.operand(test)))
    }
}
