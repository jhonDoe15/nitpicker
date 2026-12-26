//! Ported from `keyed/hits.mts`: whether a value is stored only on a miss and a hit hands it to the caller.
use super::function_reads::{Entry, FunctionReads, entry_asked, is_nothing, value_of};
use crate::typescript::rules::support::nodes::unwrap_expression;
use crate::typescript::rules::support::view::Node;

pub struct Lookup<'t, 'v> {
    pub source: &'t str,
    pub function: Node<'v>,
    pub entry: Entry,
    pub reads: &'t FunctionReads,
}

#[derive(Clone, Copy, PartialEq)]
enum Presence {
    Present,
    Absent,
}

impl Lookup<'_, '_> {
    fn asks(&self, node: Node, method: &str) -> bool {
        entry_asked(self.source, node, method).is_some_and(|entry| entry == self.entry)
    }

    fn is_read(&self, node: Node) -> bool {
        let value = value_of(node);
        if !value.is("Identifier") {
            return self.asks(value, "get");
        }
        let names = self.reads.names.get(&self.entry);
        names
            .zip(value.name())
            .is_some_and(|(names, name)| names.contains(name.as_ref()))
    }

    fn compared(&self, test: Node) -> Option<Presence> {
        let (left, right) = test.node("left").zip(test.node("right"))?;
        let compared = (self.is_read(left) && is_nothing(right)) || (self.is_read(right) && is_nothing(left));
        match test.text("operator")?.as_ref() {
            "!==" | "!=" if compared => Some(Presence::Present),
            "===" | "==" if compared => Some(Presence::Absent),
            _ => None,
        }
    }

    fn presence(&self, written: Node) -> Option<Presence> {
        let test = unwrap_expression(written);
        if test.is("UnaryExpression") && test.text("operator").as_deref() == Some("!") {
            return match self.presence(test.node("argument")?)? {
                Presence::Present => Some(Presence::Absent),
                Presence::Absent => Some(Presence::Present),
            };
        }
        if test.is("BinaryExpression") {
            return self.compared(test);
        }
        (self.is_read(test) || self.asks(test, "has")).then_some(Presence::Present)
    }

    fn leaves_on_hit(&self, statement: Node) -> bool {
        statement.is("IfStatement")
            && statement.node("test").and_then(|test| self.presence(test)) == Some(Presence::Present)
            && statement
                .node("consequent")
                .and_then(block_tail)
                .is_some_and(|tail| matches!(tail.kind(), "ReturnStatement" | "ThrowStatement"))
    }

    fn is_miss_step(&self, holder: Node, inner: Node) -> bool {
        let presence = |key: &str| holder.node(key).and_then(|test| self.presence(test));
        match holder.kind() {
            "IfStatement" | "ConditionalExpression" => {
                let wanted = if holder.node("consequent") == Some(inner) {
                    Presence::Absent
                } else {
                    Presence::Present
                };
                holder.node("test") != Some(inner) && presence("test") == Some(wanted)
            }
            "LogicalExpression" => {
                let wanted = if holder.text("operator").as_deref() == Some("&&") {
                    Presence::Absent
                } else {
                    Presence::Present
                };
                holder.node("right") == Some(inner) && presence("left") == Some(wanted)
            }
            "BlockStatement" => holder
                .nodes("body")
                .into_iter()
                .take_while(|statement| *statement != inner)
                .any(|statement| self.leaves_on_hit(statement)),
            _ => false,
        }
    }

    fn is_stored_on_miss(&self, call: Node) -> bool {
        let mut inner = call;
        for holder in call.ancestors().take_while(|ancestor| *ancestor != self.function) {
            if self.is_miss_step(holder, inner) {
                return true;
            }
            inner = holder;
        }
        false
    }

    fn serves_hits(&self) -> bool {
        let named = self.reads.names.get(&self.entry);
        self.reads.served_entries.contains(&self.entry)
            || named.is_some_and(|names| !names.is_disjoint(&self.reads.served_names))
    }

    pub fn is_stored_once_and_served(&self, call: Node) -> bool {
        let is_retried = |name: &String| {
            self.reads
                .retried_from
                .get(name)
                .is_some_and(|start| *start < call.start())
        };
        let retried = self
            .reads
            .names
            .get(&self.entry)
            .is_some_and(|names| names.iter().any(is_retried));
        self.reads.asked.contains(&self.entry) && !retried && self.is_stored_on_miss(call) && self.serves_hits()
    }
}

/// `blockTail`: the last statement of nested blocks.
fn block_tail(mut statement: Node) -> Option<Node> {
    while statement.is("BlockStatement") {
        statement = statement.nodes("body").last().copied()?;
    }
    Some(statement)
}
