//! `guards/flags.mts`: a flag that a loop raises for what it leaves out.
use super::facts::{FALSY, Fact, TRUTHY};
use super::lengths::list_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

/// A flag, and the value it has while nothing was left out.
pub struct Flag {
    name: SymbolId,
    start: bool,
}

fn flag_value(node: Option<Node>) -> Option<bool> {
    match node.filter(|node| node.is("Literal"))?.get("value") {
        Value::Bool(value) => Some(value),
        _ => None,
    }
}

/// `clearFlagOf`: the flag an assignment raises, when nothing ever sets it back.
pub fn raised_flag(scopes: &Scopes, assignment: Node) -> Option<Flag> {
    if !assignment.is("AssignmentExpression") || assignment.text("operator").as_deref() != Some("=") {
        return None;
    }
    let name = list_of(scopes, assignment.node("left")?)?;
    let definitions = scopes.defs(name);
    let start = flag_value(
        definitions
            .first()
            .filter(|first| first.node.is("VariableDeclarator"))?
            .node
            .node("init"),
    )?;
    let raises = |used: Node| {
        let set = used.parent().filter(|set| set.is("AssignmentExpression"));
        flag_value(set.and_then(|set| set.node("right"))) == Some(!start)
    };
    let mut written = scopes
        .references(name)
        .into_iter()
        .filter(|reference| reference.write)
        .map(|reference| reference.identifier);
    written
        .all(|used| definitions.iter().any(|definition| definition.name == used) || raises(used))
        .then_some(Flag { name, start })
}

impl Flag {
    pub fn is_clear(&self, scopes: &Scopes, fact: &Fact) -> bool {
        let clear = match fact.right {
            None => fact.operator == if self.start { TRUTHY } else { FALSY },
            right => fact.operator == "===" && flag_value(right) == Some(self.start),
        };
        clear && list_of(scopes, fact.left) == Some(self.name)
    }
}
