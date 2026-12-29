use crate::typescript::failures::calls::view::{View, member_name, view};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression, MemberExpression};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

#[derive(Clone, PartialEq, Debug)]
pub struct Place {
    pub root: Option<SymbolId>,
    pub path: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Held {
    pub place: Place,
    pub setter: Option<SymbolId>,
}

impl Place {
    pub fn variable(symbol: SymbolId) -> Place {
        Place {
            root: Some(symbol),
            path: Vec::new(),
        }
    }

    pub fn of(nodes: &Nodes, expression: &Expression) -> Option<Place> {
        match view(expression) {
            View::Name(name) => nodes.symbol(name).map(Place::variable),
            View::This => Some(Place {
                root: None,
                path: Vec::new(),
            }),
            View::Member(member) => Place::of_member(nodes, member),
            _ => None,
        }
    }

    pub fn of_member(nodes: &Nodes, member: &MemberExpression) -> Option<Place> {
        let mut place = Place::of(nodes, member.object())?;
        place.path.push(member_name(member)?.to_string());
        Some(place)
    }

    pub fn of_target(nodes: &Nodes, target: &AssignmentTarget) -> Option<Place> {
        match target {
            AssignmentTarget::AssignmentTargetIdentifier(name) => nodes.symbol(name).map(Place::variable),
            AssignmentTarget::StaticMemberExpression(member) => {
                let mut place = Place::of(nodes, &member.object)?;
                place.path.push(member.property.name.to_string());
                Some(place)
            }
            AssignmentTarget::PrivateFieldExpression(member) => {
                let mut place = Place::of(nodes, &member.object)?;
                place.path.push(member.field.name.to_string());
                Some(place)
            }
            _ => None,
        }
    }

    pub fn is_variable(&self) -> bool {
        self.root.is_some() && self.path.is_empty()
    }

    pub fn uses(&self, nodes: &Nodes, near: NodeId) -> Vec<NodeId> {
        match self.root {
            Some(symbol) => nodes.uses(symbol).filter_map(|used| self.along(nodes, used)).collect(),
            None => {
                let region = class_around(nodes, near).map(|class| nodes.semantic.nodes().kind(class).span());
                let Some(region) = region else { return Vec::new() };
                let this = nodes
                    .within(region)
                    .filter(|(_, kind)| matches!(kind, AstKind::ThisExpression(_)));
                this.filter_map(|(id, _)| self.along(nodes, id)).collect()
            }
        }
    }

    fn along(&self, nodes: &Nodes, from: NodeId) -> Option<NodeId> {
        let mut at = from;
        for name in &self.path {
            let here = nodes.semantic.nodes().kind(at).span();
            let (above, kind) = nodes.above(at);
            let (object, found) = match kind {
                AstKind::StaticMemberExpression(member) => (member.object.span(), member.property.name.as_str()),
                AstKind::PrivateFieldExpression(member) => (member.object.span(), member.field.name.as_str()),
                _ => return None,
            };
            if !object.contains_inclusive(here) || found != name {
                return None;
            }
            at = above;
        }
        Some(at)
    }
}

pub fn class_around(nodes: &Nodes, near: NodeId) -> Option<NodeId> {
    nodes
        .semantic
        .nodes()
        .ancestor_ids(near)
        .find(|id| matches!(nodes.semantic.nodes().kind(*id), AstKind::Class(_)))
}
