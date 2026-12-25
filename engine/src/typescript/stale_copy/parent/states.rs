//! The state of a component, and which of it a value follows.
use super::super::child::{callee_name, declarators, state_pair};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, ChainElement, Expression, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;
use std::collections::BTreeSet;

const MAX_DEPTH: usize = 6;
/// List methods whose callback says which entry is wanted.
const PICKS: [&str; 4] = ["find", "filter", "findLast", "at"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub value: SymbolId,
    pub setter: SymbolId,
}

/// The state that a value follows.
#[derive(Clone, Copy)]
pub struct Followed {
    pub state: State,
    /// The state holds the key or place of an entry, and the value is that entry.
    pub looked_up: bool,
}

pub struct States<'n, 'b> {
    pub nodes: &'n Nodes<'b>,
    pub all: Vec<State>,
}

impl<'n, 'b> States<'n, 'b> {
    pub fn of(nodes: &'n Nodes<'b>, statements: &'b [Statement<'b>]) -> States<'n, 'b> {
        let pairs = declarators(statements).filter_map(state_pair);
        States {
            nodes,
            all: pairs.map(|(value, setter)| State { value, setter }).collect(),
        }
    }

    /// The state that picks which value the expression is, so that setting it hands on another value.
    pub fn followed(&self, expression: &Expression<'b>) -> Option<Followed> {
        self.follow(expression, 0)
    }

    fn follow(&self, expression: &Expression<'b>, depth: usize) -> Option<Followed> {
        if depth > MAX_DEPTH {
            return None;
        }
        let deeper = |inner: &Expression<'b>| self.follow(inner, depth + 1);
        let looked_up = |key: &Expression<'b>| {
            Some(Followed {
                looked_up: true,
                ..deeper(key)?
            })
        };
        match expression.get_inner_expression() {
            Expression::Identifier(name) => {
                let symbol = self.nodes.symbol(name)?;
                let own = self.all.iter().copied().find(|state| state.value == symbol);
                own.map(|state| Followed {
                    state,
                    looked_up: false,
                })
                .or_else(|| deeper(self.nodes.initializer(name)?))
            }
            Expression::StaticMemberExpression(member) => deeper(&member.object),
            Expression::ComputedMemberExpression(member) => {
                looked_up(&member.expression).or_else(|| deeper(&member.object))
            }
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => deeper(&member.object),
                ChainElement::ComputedMemberExpression(member) => {
                    looked_up(&member.expression).or_else(|| deeper(&member.object))
                }
                ChainElement::CallExpression(call) => self.called(call, depth),
                _ => None,
            },
            Expression::LogicalExpression(logical) => match logical.operator {
                LogicalOperator::And => deeper(&logical.right),
                _ => deeper(&logical.left),
            },
            Expression::ConditionalExpression(choice) => {
                deeper(&choice.consequent).or_else(|| deeper(&choice.alternate))
            }
            Expression::CallExpression(call) => self.called(call, depth),
            _ => None,
        }
    }

    fn called(&self, call: &'b oxc_ast::ast::CallExpression<'b>, depth: usize) -> Option<Followed> {
        let name = callee_name(call)?;
        let first = call.arguments.first().and_then(Argument::as_expression)?;
        if name == "useMemo" {
            let Expression::ArrowFunctionExpression(arrow) = first else {
                return None;
            };
            return self.follow(arrow.get_expression()?, depth + 1);
        }
        if name.starts_with("use") {
            return None;
        }
        if PICKS.contains(&name) {
            let state = self.named(first.span()).first().copied()?;
            return Some(Followed { state, looked_up: true });
        }
        call.arguments
            .iter()
            .filter_map(Argument::as_expression)
            .find_map(|argument| self.follow(argument, depth + 1))
    }

    /// `useState(null)` or `useState()`.
    pub fn starts_empty(&self, state: State) -> bool {
        let init = self
            .nodes
            .declarator(state.value)
            .and_then(|declarator| declarator.init.as_ref());
        let Some(Expression::CallExpression(call)) = init.map(Expression::get_inner_expression) else {
            return false;
        };
        call.arguments.first().is_none_or(|first| match first {
            Argument::NullLiteral(_) => true,
            Argument::Identifier(name) => name.name == "undefined",
            _ => false,
        })
    }

    fn named(&self, region: Span) -> Vec<State> {
        let names: Vec<SymbolId> = self.nodes.names(region).collect();
        self.all
            .iter()
            .copied()
            .filter(|state| names.contains(&state.value))
            .collect()
    }

    /// The name a function of the component goes by, straight or through `useCallback`.
    pub fn own_name(&self, function: NodeId) -> Option<SymbolId> {
        let nodes = self.nodes.semantic.nodes();
        if let AstKind::Function(found) = nodes.kind(function)
            && let Some(id) = &found.id
        {
            return id.symbol_id.get();
        }
        let (above, mut kind) = self.nodes.above(function);
        if matches!(kind, AstKind::CallExpression(call) if callee_name(call) == Some("useCallback")) {
            kind = self.nodes.above(above).1;
        }
        match kind {
            AstKind::VariableDeclarator(declarator) => declarator.id.get_binding_identifier()?.symbol_id.get(),
            _ => None,
        }
    }

    /// Every name a piece of code depends on, through the variables it is worked out from.
    pub fn reads(&self, region: Span) -> BTreeSet<SymbolId> {
        let mut seen = BTreeSet::new();
        let mut open: Vec<SymbolId> = self.nodes.names(region).collect();
        while let Some(symbol) = open.pop() {
            if !seen.insert(symbol) || self.all.iter().any(|state| state.value == symbol) {
                continue;
            }
            if let AstKind::VariableDeclarator(declarator) = self.nodes.declaration(symbol)
                && let Some(init) = &declarator.init
            {
                open.extend(self.nodes.names(init.span()));
            }
        }
        seen
    }
}
