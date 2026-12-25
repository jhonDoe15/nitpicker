//! `tables/inputs.mts`: what a function reads from outside to build a table: its parameters and the names around it.
use super::changes::changes_within;
use crate::typescript::rules::repeated_runs::invariance::is_plain_path;
use crate::typescript::rules::repeated_work::{code_nodes, is_const_declarator};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use std::collections::BTreeSet;

const VARYING: &[&str] = &["AwaitExpression", "ThisExpression", "YieldExpression"];

#[derive(Clone, Default)]
pub struct Inputs<'v> {
    pub parameters: BTreeSet<usize>,
    /// Where the names of the code around the function are declared.
    pub around: Vec<Node<'v>>,
}

struct Reading<'c, 'a, 'v> {
    scopes: &'c Scopes<'a, 'v>,
    function: Node<'v>,
    inputs: Inputs<'v>,
    pending: Vec<Node<'v>>,
}

impl<'v> Reading<'_, '_, 'v> {
    fn parameter(&mut self, definition: &Def<'v>) -> bool {
        let params = self.function.list("params");
        let index = params.iter().position(|param| param.is_some_and(|param| !param.is("RestElement") && param.contains(definition.name)));
        index.map(|index| self.inputs.parameters.insert(index)).is_some()
    }

    fn constant(&mut self, definition: &Def<'v>) -> bool {
        let value = definition.node.node("init").filter(|value| is_const_declarator(definition.node) && is_plain_path(*value));
        value.map(|value| self.pending.push(value)).is_some()
    }

    /// Whether the name stands for something that is known to stay the same while the function runs.
    fn name(&mut self, expression: Node<'v>, name: Node<'v>) -> bool {
        let found = defs(self.scopes, name);
        let Some(definition) = found.first() else { return name.name().as_deref() != Some("arguments") };
        if expression.contains(definition.name) || !matches!(definition.kind, DefKind::Parameter | DefKind::Variable) {
            return expression.contains(definition.name) || !self.function.contains(definition.name) || definition.kind == DefKind::Type;
        }
        if changes_within(self.scopes, name, None) {
            return false;
        }
        if !self.function.contains(definition.name) {
            self.inputs.around.push(definition.name);
            return true;
        }
        if definition.kind == DefKind::Parameter { self.parameter(definition) } else { self.constant(definition) }
    }
}

/// `inputsOf`: nothing when a value is read that may differ from call to call for another reason.
pub fn inputs_of<'v>(scopes: &Scopes<'_, 'v>, function: Node<'v>, expressions: &[Node<'v>]) -> Option<Inputs<'v>> {
    let mut reading = Reading { scopes, function, inputs: Inputs::default(), pending: expressions.to_vec() };
    while let Some(expression) = reading.pending.pop() {
        for node in code_nodes(expression) {
            if VARYING.contains(&node.kind()) || (node.is("Identifier") && !reading.name(expression, node)) {
                return None;
            }
        }
    }
    Some(reading.inputs)
}
