//! What a component does with a state that started as a prop.
use super::callee_name;
use super::derive::Sources;
use super::forms::{once, runs_once};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::LogicalOperator;
use std::collections::BTreeSet;

pub struct Uses<'n, 'b> {
    pub nodes: &'n Nodes<'b>,
    pub props: Sources<'n, 'b>,
    pub body: Span,
    pub component: NodeId,
}

fn is_effect(name: &str) -> bool {
    name.starts_with("use")
        && !matches!(
            name,
            "useState" | "useMemo" | "useCallback" | "useRef" | "useReducer" | "useContext" | "useId"
        )
}

impl Uses<'_, '_> {
    /// A piece of code, or a variable or function of the component that it names, holds what is looked for.
    fn reaches(&self, region: Span, wanted: &dyn Fn(Span) -> bool) -> bool {
        let mut seen = BTreeSet::new();
        let mut open = vec![region];
        while let Some(region) = open.pop() {
            if wanted(region) {
                return true;
            }
            for symbol in self.nodes.names(region).filter(|symbol| seen.insert(*symbol)) {
                let declared = self.nodes.declaration(symbol);
                let state = matches!(declared, AstKind::VariableDeclarator(found)
                    if super::state_pair(found).is_some());
                if !state
                    && self.body.contains_inclusive(declared.span())
                    && matches!(declared, AstKind::VariableDeclarator(_) | AstKind::Function(_))
                {
                    open.push(declared.span());
                }
            }
        }
        false
    }

    fn reads(&self, region: Span, prop: &str) -> bool {
        self.reaches(region, &|span| self.props.reads(span, prop))
    }

    /// The value itself is read, not only whether there is one or whether it still is the same.
    pub fn is_shown(&self, value: SymbolId) -> bool {
        self.nodes.uses(value).any(|id| match self.nodes.above(id).1 {
            AstKind::ArrayExpression(_) => self
                .nodes
                .semantic
                .nodes()
                .ancestor_kinds(id)
                .any(|above| matches!(above, AstKind::ReturnStatement(_))),
            AstKind::IfStatement(_) | AstKind::UnaryExpression(_) => false,
            AstKind::BinaryExpression(compared) => !compared.operator.is_equality(),
            _ => true,
        })
    }

    /// The prop is shown in place of the state, as in an input that works with and without a value from outside.
    pub fn is_second(&self, value: SymbolId, prop: &str) -> bool {
        let nodes = self.nodes.semantic.nodes();
        self.nodes.uses(value).any(|id| {
            let span = nodes.kind(id).span();
            let bare = |side: &Expression| side.get_inner_expression().span() == span;
            nodes
                .ancestor_kinds(id)
                .take_while(|above| self.body.contains_inclusive(above.span()))
                .any(|above| {
                    let (one, other) = match above {
                        AstKind::LogicalExpression(either) if either.operator != LogicalOperator::And => {
                            (&either.left, &either.right)
                        }
                        AstKind::ConditionalExpression(choice) => {
                            let direct = bare(&choice.consequent) || bare(&choice.alternate);
                            if direct && self.reads(choice.test.span(), prop) {
                                return true;
                            }
                            let held = |side: &Expression, other: &Expression| {
                                side.span().contains_inclusive(span) && self.props.reads(other.span(), prop)
                            };
                            return held(&choice.consequent, &choice.alternate)
                                || held(&choice.alternate, &choice.consequent);
                        }
                        _ => return false,
                    };
                    bare(one) && self.reads(other.span(), prop) || bare(other) && self.reads(one.span(), prop)
                })
        })
    }

    /// The component may set the state again: from the prop in a handler, or at all in an effect, while it renders or
    /// in a hook that gets the setter.
    pub fn is_kept(&self, setter: SymbolId, prop: &str) -> bool {
        let nodes = self.nodes.semantic.nodes();
        let sets = |region: Span| self.reaches(region, &|span| self.nodes.names(span).any(|name| name == setter));
        let hook = self.nodes.within(self.body).any(|(_, kind)| match kind {
            AstKind::CallExpression(call) if callee_name(call).is_some_and(is_effect) => {
                !runs_once(call) && sets(call.span)
            }
            _ => false,
        });
        hook || self.nodes.uses(setter).any(|id| match nodes.parent_kind(id) {
            AstKind::CallExpression(call) if !once(self.nodes, id) => {
                let rendering = self.nodes.function(id) == Some(self.component);
                rendering || call.arguments.iter().any(|argument| self.reads(argument.span(), prop))
            }
            _ => false,
        })
    }
}
