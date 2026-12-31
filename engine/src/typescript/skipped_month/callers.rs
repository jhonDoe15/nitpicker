use super::start::{Dates, Start};
use crate::typescript::failures::calls::view::argument;
use crate::typescript::failures::reads::links::{Key, Scope};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use std::collections::{HashMap, HashSet};

pub type Param = (Key, usize);

pub fn param(nodes: &Nodes, scope: &Scope, symbol: SymbolId) -> Option<Param> {
    let declared: NodeId = nodes.semantic.scoping().symbol_declaration(symbol);
    let function = nodes.function(declared)?;
    let params = match nodes.semantic.nodes().kind(function) {
        AstKind::Function(found) => &found.params,
        AstKind::ArrowFunctionExpression(found) => &found.params,
        _ => return None,
    };
    let index = params.items.iter().position(|param| {
        param
            .pattern
            .get_binding_identifier()
            .is_some_and(|name| name.symbol_id.get() == Some(symbol))
    })?;
    Some((scope.key_of(function), index))
}

#[derive(Default)]
pub struct Given {
    pub first: HashSet<Param>,
    pub other: HashSet<Param>,
}

impl Given {
    pub fn add(&mut self, more: Given) {
        self.first.extend(more.first);
        self.other.extend(more.other);
    }

    pub fn is_first(&self, param: &Param) -> bool {
        self.first.contains(param) && !self.other.contains(param)
    }
}

pub fn given<'b>(nodes: &Nodes<'b>, scope: &Scope<'_, 'b>, asked: &HashMap<Key, HashSet<usize>>) -> Given {
    let dates = Dates::new(nodes);
    let mut given = Given::default();
    for node in nodes.semantic.nodes().iter() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        let Some(key) = scope.target(&call.callee) else {
            continue;
        };
        for index in asked.get(&key).into_iter().flatten() {
            let start = argument(call, *index).map(|value| dates.origin(value).start);
            let known = if start == Some(Start::First) {
                &mut given.first
            } else {
                &mut given.other
            };
            known.insert((key.clone(), *index));
        }
    }
    given
}
