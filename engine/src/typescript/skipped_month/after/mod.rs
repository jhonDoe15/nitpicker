mod calls;
mod compared;
mod reads;
mod shown;

use super::place::{Held, Place};
use super::start::Dates;
use crate::typescript::unrounded_cents::known::schema::key_name;
use compared::is_filter;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use shown::Shown;
use std::collections::{HashMap, HashSet};

const MAX_STEPS: usize = 20_000;

pub struct SetDay<'b> {
    pub id: NodeId,
    pub span: Span,
    pub day: &'b Expression<'b>,
    pub alone: bool,
}

#[derive(Default)]
pub struct After<'b> {
    pub strong: bool,
    pub weak: bool,
    pub day: bool,
    pub whole: bool,
    pub corrected: bool,
    pub rough: bool,
    pub escaped: bool,
    pub held: bool,
    pub returned: bool,
    pub names: Vec<String>,
    pub saved: Vec<Span>,
    pub sets: Vec<SetDay<'b>>,
}

pub struct Walk<'w, 'n, 'b> {
    dates: &'w Dates<'n, 'b>,
    held: Option<&'w Held>,
    place: Option<Place>,
    step: Option<(NodeId, Span)>,
    after: After<'b>,
    steps: usize,
    seen: HashSet<NodeId>,
    followed: HashSet<SymbolId>,
    entered: HashMap<NodeId, NodeId>,
}

impl<'w, 'n, 'b> Walk<'w, 'n, 'b> {
    pub fn new(dates: &'w Dates<'n, 'b>, held: Option<&'w Held>, place: Option<Place>) -> Self {
        Walk {
            dates,
            held,
            place,
            step: None,
            after: After::default(),
            steps: 0,
            seen: HashSet::new(),
            followed: HashSet::new(),
            entered: HashMap::new(),
        }
    }

    pub fn everywhere(mut self, uses: Vec<NodeId>) -> Option<After<'b>> {
        for used in uses {
            self.up(used);
        }
        (self.steps < MAX_STEPS).then_some(self.after)
    }

    pub fn from(mut self, step: (NodeId, Span), uses: Vec<NodeId>) -> Option<After<'b>> {
        self.step = Some(step);
        self.up(step.0);
        self.everywhere(uses)
    }

    fn here(&self, id: NodeId) -> Span {
        self.dates.nodes.semantic.nodes().kind(id).span()
    }

    fn up(&mut self, id: NodeId) {
        self.steps += 1;
        if self.steps < MAX_STEPS && self.seen.insert(id) {
            self.parent(id);
        }
    }

    fn parent(&mut self, id: NodeId) {
        let here = self.here(id);
        let (above_id, above) = self.dates.nodes.above(id);
        match above {
            AstKind::StaticMemberExpression(member) if member.object.span().contains_inclusive(here) => {
                let (call_id, call) = self.dates.nodes.above(above_id);
                if let AstKind::CallExpression(call) = call
                    && call.callee.span().contains_inclusive(member.span)
                {
                    self.method(call_id, call, member.property.name.as_str());
                }
            }
            AstKind::ComputedMemberExpression(member) if member.object.span().contains_inclusive(here) => {
                self.up(above_id);
            }
            AstKind::CallExpression(call) => self.call(above_id, call, here),
            AstKind::NewExpression(new) => self.made(above_id, new),
            AstKind::VariableDeclarator(variable) => {
                if let Some(name) = variable.id.get_binding_identifier() {
                    self.after.names.push(name.name.to_string());
                    if let Some(symbol) = name.symbol_id.get() {
                        self.variable(symbol);
                    }
                }
            }
            AstKind::AssignmentExpression(set) if set.right.span().contains_inclusive(here) => {
                self.assigned(above_id, set);
            }
            AstKind::ObjectProperty(property) => {
                let name = key_name(&property.key).unwrap_or_default();
                self.field(above_id, name);
            }
            AstKind::ReturnStatement(_) => {
                if let Some(function) = self.dates.nodes.function(above_id) {
                    self.gives(function);
                }
            }
            AstKind::ArrowFunctionExpression(_) => self.gives(above_id),
            AstKind::ExpressionStatement(_) => self.statement(above_id),
            AstKind::BinaryExpression(binary) => self.compared(above_id, binary, here),
            AstKind::TemplateLiteral(_) => self.after.whole = true,
            AstKind::ConditionalExpression(either) if !either.test.span().contains_inclusive(here) => {
                self.up(above_id);
            }
            AstKind::LogicalExpression(_) | AstKind::AwaitExpression(_) => self.up(above_id),
            AstKind::SequenceExpression(all) if all.expressions.last().is_some_and(|last| last.span() == here) => {
                self.up(above_id);
            }
            AstKind::ArrayExpression(_) | AstKind::SpreadElement(_) => self.after.escaped = true,
            AstKind::JSXExpressionContainer(_) => self.in_page(above_id),
            _ => {}
        }
    }

    fn in_page(&mut self, id: NodeId) {
        if let (_, AstKind::JSXAttribute(attribute)) = self.dates.nodes.above(id) {
            let name = attribute
                .name
                .as_identifier()
                .map(|name| name.name.to_ascii_lowercase())
                .unwrap_or_default();
            self.after.rough |= name.starts_with("min") || name.starts_with("max");
            self.after.escaped = true;
        } else {
            self.after.whole = true;
        }
    }

    fn statement(&mut self, id: NodeId) {
        let (body, kind) = self.dates.nodes.above(id);
        if matches!(kind, AstKind::FunctionBody(_))
            && let (arrow, AstKind::ArrowFunctionExpression(found)) = self.dates.nodes.above(body)
            && found.get_expression().is_some()
        {
            self.gives(arrow);
        }
    }

    fn show(&mut self, id: NodeId, shown: Shown) {
        match shown {
            Shown::Month => self.after.strong = true,
            Shown::Whole => {
                self.after.whole = true;
                self.up(id);
            }
            Shown::Other => {}
        }
    }

    fn field(&mut self, id: NodeId, name: String) {
        self.after.escaped = true;
        self.after.rough |= is_filter(&name);
        self.after.names.push(name);
        for kind in self.dates.nodes.semantic.nodes().ancestor_kinds(id) {
            match kind {
                AstKind::ObjectProperty(property) => {
                    self.after.rough |= key_name(&property.key).is_some_and(|name| is_filter(&name));
                }
                AstKind::ObjectExpression(_) | AstKind::ArrayExpression(_) => {}
                AstKind::CallExpression(call) => {
                    self.saved(call);
                    return;
                }
                _ => return,
            }
        }
    }
}
