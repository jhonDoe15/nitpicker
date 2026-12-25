//! Ported from `keyed/hits.mts`: whether a value is stored only on a miss and a hit hands it to the caller.
use super::makers::{own_nodes, returned_from, static_method};
use crate::typescript::rules::runtime::lifecycles::close::unwrap_expression;
use crate::typescript::rules::runtime::lifecycles::scopes::source_of;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::Node;
use std::collections::{HashMap, HashSet};

/// The maps and keys each function calls `get` or `has` with, by the start of the function.
pub type AskedMaps = HashMap<u32, HashSet<(String, String)>>;

pub struct Lookup<'t, 'v> {
    pub source: &'t str,
    pub function: Node<'v>,
    pub map: &'t str,
    pub key: &'t str,
}

#[derive(Clone, Copy, PartialEq)]
enum Presence {
    Present,
    Absent,
}

struct Reads<'l, 't, 'v> {
    lookup: &'l Lookup<'t, 'v>,
    names: HashSet<String>,
}

fn value_of(node: Node) -> Node {
    let inner = unwrap_expression(node);
    let awaited = if inner.is("AwaitExpression") { inner.node("argument") } else { None };
    awaited.map_or(inner, unwrap_expression)
}

fn asks(lookup: &Lookup, node: Node, method: &str) -> bool {
    let Some((name, receiver)) = static_method(node) else { return false };
    let Some(key) = node.nodes("arguments").first().copied() else { return false };
    name == method
        && source_of(lookup.source, unwrap_expression(receiver)) == lookup.map
        && source_of(lookup.source, unwrap_expression(key)) == lookup.key
}

fn read_names(lookup: &Lookup) -> HashSet<String> {
    let Some(body) = lookup.function.node("body") else { return HashSet::new() };
    let assigned = own_nodes(body).into_iter().filter_map(|node| match node.kind() {
        "VariableDeclarator" => node.node("id").zip(node.node("init")),
        "AssignmentExpression" => node.node("left").zip(node.node("right")),
        _ => None,
    });
    assigned.filter(|(_, value)| asks(lookup, value_of(*value), "get")).filter_map(|(name, _)| name_of(Some(name))).collect()
}

fn is_nothing(node: Node) -> bool {
    (node.is("Identifier") && node.name().as_deref() == Some("undefined"))
        || node.is_null_value()
        || (node.is("UnaryExpression") && node.text("operator").as_deref() == Some("void"))
}

impl Reads<'_, '_, '_> {
    fn is_read(&self, node: Node) -> bool {
        let value = value_of(node);
        if value.is("Identifier") { value.name().is_some_and(|name| self.names.contains(name.as_ref())) } else { asks(self.lookup, value, "get") }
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
        (self.is_read(test) || asks(self.lookup, test, "has")).then_some(Presence::Present)
    }

    fn leaves_on_hit(&self, statement: Node) -> bool {
        statement.is("IfStatement")
            && statement.node("test").and_then(|test| self.presence(test)) == Some(Presence::Present)
            && statement.node("consequent").and_then(block_tail).is_some_and(|tail| matches!(tail.kind(), "ReturnStatement" | "ThrowStatement"))
    }

    fn is_miss_step(&self, holder: Node, inner: Node) -> bool {
        let presence = |key: &str| holder.node(key).and_then(|test| self.presence(test));
        match holder.kind() {
            "IfStatement" | "ConditionalExpression" => {
                let wanted = if holder.node("consequent") == Some(inner) { Presence::Absent } else { Presence::Present };
                holder.node("test") != Some(inner) && presence("test") == Some(wanted)
            }
            "LogicalExpression" => {
                let wanted = if holder.text("operator").as_deref() == Some("&&") { Presence::Absent } else { Presence::Present };
                holder.node("right") == Some(inner) && presence("left") == Some(wanted)
            }
            "BlockStatement" => holder.nodes("body").into_iter().take_while(|statement| *statement != inner).any(|statement| self.leaves_on_hit(statement)),
            _ => false,
        }
    }

    fn is_stored_on_miss(&self, call: Node) -> bool {
        let mut inner = call;
        for holder in call.ancestors().take_while(|ancestor| *ancestor != self.lookup.function) {
            if self.is_miss_step(holder, inner) {
                return true;
            }
            inner = holder;
        }
        false
    }

    fn is_served(&self, value: Node) -> bool {
        let inner = value_of(value);
        let served = |key: &str| inner.node(key).is_some_and(|part| self.is_served(part));
        match inner.kind() {
            "LogicalExpression" => served("left") || served("right"),
            "ConditionalExpression" => served("consequent") || served("alternate"),
            "CallExpression" => match static_method(inner) {
                Some((name, receiver)) if name == "then" => self.is_served(receiver),
                _ => self.is_read(inner),
            },
            _ => self.is_read(inner),
        }
    }

    fn serves_hits(&self) -> bool {
        let function = self.lookup.function;
        let nodes = function.node("body").map(own_nodes).unwrap_or_default();
        let awaited = nodes.into_iter().filter(|node| node.is("AwaitExpression")).filter_map(|node| node.node("argument"));
        returned_from(function).into_iter().chain(awaited).any(|value| self.is_served(value))
    }
}

/// `blockTail`: the last statement of nested blocks.
fn block_tail(mut statement: Node) -> Option<Node> {
    while statement.is("BlockStatement") {
        statement = statement.nodes("body").last().copied()?;
    }
    Some(statement)
}

fn entries_asked_in(lookup: &Lookup) -> HashSet<(String, String)> {
    let written = |node: Node| source_of(lookup.source, unwrap_expression(node)).to_string();
    let entry = |node: Node| {
        let (_, receiver) = static_method(node).filter(|(name, _)| name == "get" || name == "has")?;
        Some((written(receiver), written(*node.nodes("arguments").first()?)))
    };
    lookup.function.node("body").map(own_nodes).unwrap_or_default().into_iter().filter_map(entry).collect()
}

pub fn is_stored_once_and_served(lookup: &Lookup, asked: &mut AskedMaps, call: Node) -> bool {
    let entry = (lookup.map.to_string(), lookup.key.to_string());
    if !asked.entry(lookup.function.start()).or_insert_with(|| entries_asked_in(lookup)).contains(&entry) {
        return false;
    }
    let reads = Reads { lookup, names: read_names(lookup) };
    reads.is_stored_on_miss(call) && reads.serves_hits()
}
