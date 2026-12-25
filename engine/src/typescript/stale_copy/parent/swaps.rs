//! What sets another value of a state while a child that got the first one is still there.
use super::picks::Picks;
use super::shown::{Shown, returns};
use super::states::{Followed, States};
use crate::typescript::stale_copy::child::{callee_name, is_look};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, JSXAttributeItem, JSXOpeningElement, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

const MAX_DEPTH: usize = 3;

enum Trigger {
    /// The attribute of an element that runs it.
    Event(NodeId),
    Effect,
}

pub struct Site<'s, 'n, 'b> {
    pub states: &'s States<'n, 'b>,
    pub component: NodeId,
    pub followed: Followed,
    pub body: Span,
    pub statements: &'b [Statement<'b>],
    /// The element that renders the child.
    pub element: Span,
    pub shown: Shown,
    /// The child or something around it lies over the page.
    pub covers: bool,
}

impl<'b> Site<'_, '_, 'b> {
    /// The function goes no further while the state holds something.
    fn is_guarded(&self, function: NodeId, at: u32) -> bool {
        let statements = match self.states.nodes.semantic.nodes().kind(function) {
            AstKind::Function(found) => found.body.as_ref().map(|body| &body.statements),
            AstKind::ArrowFunctionExpression(found) => found.get_function_body().map(|body| &body.statements),
            _ => None,
        };
        let holds = |test: &Expression| {
            matches!(test.get_inner_expression(), Expression::Identifier(name)
                if self.states.nodes.symbol(name) == Some(self.followed.state.value))
        };
        statements.is_some_and(|statements| {
            let before = statements.iter().take_while(|statement| statement.span().end <= at);
            before.into_iter().any(|statement| match statement {
                Statement::IfStatement(branch) => returns(&branch.consequent) && holds(&branch.test),
                _ => false,
            })
        })
    }

    /// What runs the code at a node.
    fn triggers(&self, id: NodeId, depth: usize, seen: &mut Vec<SymbolId>) -> Vec<Trigger> {
        let nodes = self.states.nodes.semantic.nodes();
        let start = nodes.kind(id).span().start;
        for above in nodes.ancestor_ids(id) {
            match nodes.kind(above) {
                AstKind::JSXAttribute(_) => return vec![Trigger::Event(above)],
                AstKind::CallExpression(call) if callee_name(call).is_some_and(|name| name.ends_with("Effect")) => {
                    return vec![Trigger::Effect];
                }
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => {
                    if above == self.component || self.is_guarded(above, start) {
                        return Vec::new();
                    }
                    if let Some(name) = self.states.own_name(above) {
                        if depth >= MAX_DEPTH || seen.contains(&name) {
                            return Vec::new();
                        }
                        seen.push(name);
                        let uses = self.states.nodes.uses(name);
                        return uses.flat_map(|used| self.triggers(used, depth + 1, seen)).collect();
                    }
                }
                _ => {}
            }
        }
        Vec::new()
    }

    /// The control, or something around it, is switched off or hidden for some values of the state.
    fn is_off(&self, attribute: NodeId) -> bool {
        let nodes = self.states.nodes.semantic.nodes();
        let switches = |element: &JSXOpeningElement| {
            element.attributes.iter().any(|other| {
                let JSXAttributeItem::Attribute(other) = other else {
                    return false;
                };
                let hides = match self.states.nodes.text(other.name.span()) {
                    "disabled" | "aria-disabled" | "hidden" | "inert" => true,
                    "className" | "style" => {
                        let text = self.states.nodes.text(other.span);
                        ["hidden", "none", "invisible"].iter().any(|word| text.contains(word))
                    }
                    _ => false,
                };
                hides && self.states.reads(other.span).contains(&self.followed.state.value)
            })
        };
        nodes
            .ancestor_kinds(attribute)
            .take_while(|above| self.body.contains_inclusive(above.span()))
            .any(|above| matches!(above, AstKind::JSXElement(around) if switches(&around.opening_element)))
    }

    /// The control that an attribute belongs to can be used while the child is on screen.
    fn is_usable(&self, attribute: NodeId) -> bool {
        let nodes = self.states.nodes.semantic.nodes();
        let AstKind::JSXOpeningElement(element) = nodes.parent_kind(attribute) else {
            return false;
        };
        if self.element.contains_inclusive(element.span) || self.is_off(attribute) {
            return false;
        }
        let shown = Shown::of(self.states, attribute, self.body, self.statements);
        self.shown.when.is_empty() || !self.covers && shown.is_beside(&self.shown)
    }

    /// Only the state itself decides whether the child is there, so setting another value leaves it there.
    fn stays(&self) -> bool {
        let scoping = self.states.nodes.semantic.scoping();
        let decides = |symbol: SymbolId| {
            self.states.all.iter().any(|other| other.value == symbol) || is_look(scoping.symbol_name(symbol))
        };
        let own = self.followed.state.value;
        let mut read = self.shown.when.iter().flat_map(|condition| &condition.reads);
        !self.shown.aside && self.shown.returned.is_some() && read.all(|symbol| *symbol == own || !decides(*symbol))
    }

    /// The code at a use of the setter picks another value.
    fn sets_another(&self, used: NodeId) -> bool {
        let picks = Picks {
            states: self.states,
            followed: self.followed,
        };
        match self.states.nodes.above(used).1 {
            AstKind::CallExpression(call)
                if call
                    .callee
                    .span()
                    .contains_inclusive(self.states.nodes.semantic.nodes().kind(used).span()) =>
            {
                let argument = call.arguments.first().and_then(|argument| argument.as_expression());
                argument.is_some_and(|argument| picks.is_another(argument))
            }
            AstKind::JSXExpressionContainer(_) => {
                picks.is_choice(used) || self.shown.when.is_empty() && picks.is_handed_over(used)
            }
            _ => false,
        }
    }

    pub fn is_swapped(&self) -> bool {
        if !self.stays() {
            return false;
        }
        let uses = self
            .states
            .nodes
            .uses(self.followed.state.setter)
            .filter(|used| self.sets_another(*used));
        uses.flat_map(|used| self.triggers(used, 0, &mut Vec::new()))
            .any(|trigger| match trigger {
                Trigger::Event(attribute) => self.is_usable(attribute),
                Trigger::Effect => self.shown.when.is_empty(),
            })
    }
}
