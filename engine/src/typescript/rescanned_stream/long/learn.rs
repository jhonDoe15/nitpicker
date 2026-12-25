//! What holds a length from the data: variables by their symbol, members of `this` by their class, members of other
//! objects by the name of the object and their own, and the functions that return one.
use super::super::sources::{Place, Sources};
use super::length::{Lengths, is_measure};
use crate::typescript::server_actions::scan::called as last_name;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Expression, ObjectExpression, ObjectPropertyKind, PropertyKey, VariableDeclarator,
};
use oxc_semantic::NodeId;
use oxc_syntax::operator::AssignmentOperator;

const PASSES: usize = 5;

enum Found {
    Held(Place),
    Field(String, String),
    Returned(NodeId),
    ReturnedField(NodeId, String),
}

impl Lengths {
    pub fn of(sources: &Sources, text: &str) -> Lengths {
        let header = text.to_ascii_lowercase().contains("content-length");
        let mut lengths = Lengths {
            header,
            ..Lengths::default()
        };
        for _ in 0..PASSES {
            let found: Vec<Found> = sources
                .nodes
                .semantic
                .nodes()
                .iter()
                .flat_map(|node| lengths.found(sources, node.id()))
                .collect();
            let before = lengths.count();
            for each in found {
                match each {
                    Found::Held(place) => lengths.held.insert(place),
                    Found::Field(owner, name) => lengths.fields.insert((owner, name)),
                    Found::Returned(function) => lengths.returns.insert(function),
                    Found::ReturnedField(function, name) => lengths.returned_fields.insert((function, name)),
                };
            }
            if before == lengths.count() {
                break;
            }
        }
        lengths
    }

    fn count(&self) -> usize {
        self.held.len() + self.fields.len() + self.returns.len() + self.returned_fields.len()
    }

    /// What one node shows to hold a length.
    fn found(&self, sources: &Sources<'_>, id: NodeId) -> Vec<Found> {
        match sources.kind(id) {
            AstKind::VariableDeclarator(declarator) => self.declared(sources, declarator),
            AstKind::AssignmentExpression(set) if set.operator == AssignmentOperator::Assign => {
                let Some(place) = sources.target(&set.left) else {
                    return Vec::new();
                };
                let (owner, member) = match &set.left {
                    AssignmentTarget::AssignmentTargetIdentifier(name) => (Some(name.name.as_str()), None),
                    AssignmentTarget::StaticMemberExpression(member) => {
                        let other = !matches!(member.object, Expression::ThisExpression(_));
                        let owner = last_name(&member.object).filter(|_| other);
                        (
                            Some(member.property.name.as_str()),
                            owner.map(|owner| (owner, &member.property.name)),
                        )
                    }
                    _ => (None, None),
                };
                let mut found = owner.map_or_else(Vec::new, |owner| self.members(sources, owner, &place, &set.right));
                if self.is_length(sources, &set.right) {
                    found.push(match member {
                        Some((owner, name)) => Found::Field(owner.to_string(), name.to_string()),
                        None => Found::Held(place),
                    });
                }
                found
            }
            AstKind::ObjectProperty(property) => match (&property.key, property.value.get_inner_expression()) {
                (PropertyKey::StaticIdentifier(key), Expression::ObjectExpression(object)) => {
                    let names = self.lengths_in(sources, object).into_iter();
                    names.map(|name| Found::Field(key.name.to_string(), name)).collect()
                }
                _ => Vec::new(),
            },
            AstKind::CallExpression(call) => {
                let Some(function) = sources.function_of(&call.callee) else {
                    return Vec::new();
                };
                let passed = call.arguments.iter().enumerate().filter_map(|(at, argument)| {
                    let place = sources.parameter_place(function, at)?;
                    let name = sources.nodes.semantic.scoping().symbol_name(place.symbol?);
                    Some(((name.to_string(), place), argument.as_expression()?))
                });
                let found = passed.flat_map(|((name, place), argument)| {
                    let mut found = self.members(sources, &name, &place, argument);
                    if self.is_length(sources, argument) {
                        found.push(Found::Held(place));
                    }
                    found
                });
                found.collect()
            }
            AstKind::ReturnStatement(leave) => {
                let function = sources.function_around(id);
                function
                    .zip(leave.argument.as_ref())
                    .map_or_else(Vec::new, |(function, value)| self.returned(sources, function, value))
            }
            AstKind::ArrowFunctionExpression(arrow) => arrow
                .get_expression()
                .map_or_else(Vec::new, |value| self.returned(sources, id, value)),
            _ => Vec::new(),
        }
    }

    fn returned<'b>(&self, sources: &Sources<'b>, function: NodeId, value: &'b Expression<'b>) -> Vec<Found> {
        match value.get_inner_expression() {
            Expression::ObjectExpression(object) => {
                let names = self.lengths_in(sources, object).into_iter();
                names.map(|name| Found::ReturnedField(function, name)).collect()
            }
            _ if self.is_length(sources, value) => vec![Found::Returned(function)],
            _ => Vec::new(),
        }
    }

    /// The members of an object that is written out which hold a length.
    fn lengths_in<'b>(&self, sources: &Sources<'b>, object: &'b ObjectExpression<'b>) -> Vec<String> {
        let held = object.properties.iter().filter_map(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                return None;
            };
            let PropertyKey::StaticIdentifier(key) = &property.key else {
                return None;
            };
            self.is_length(sources, &property.value).then(|| key.name.to_string())
        });
        held.collect()
    }

    /// The members with a length of what a name is set to: an object, or what a function of the file returns.
    fn members<'b>(&self, sources: &Sources<'b>, owner: &str, place: &Place, value: &'b Expression<'b>) -> Vec<Found> {
        let names = self.names_in(sources, value).into_iter();
        let found = names.map(|name| {
            if is_measure(&name) {
                Found::Held(place.with(&name))
            } else {
                Found::Field(owner.to_string(), name)
            }
        });
        found.collect()
    }

    fn names_in<'b>(&self, sources: &Sources<'b>, value: &'b Expression<'b>) -> Vec<String> {
        match value.get_inner_expression() {
            Expression::ObjectExpression(object) => self.lengths_in(sources, object),
            Expression::CallExpression(call) => {
                let called = sources.function_of(&call.callee);
                let returned = self
                    .returned_fields
                    .iter()
                    .filter(|(function, _)| Some(*function) == called);
                returned.map(|(_, name)| name.clone()).collect()
            }
            _ => Vec::new(),
        }
    }

    fn declared<'b>(&self, sources: &Sources<'b>, declarator: &'b VariableDeclarator<'b>) -> Vec<Found> {
        let Some(value) = &declarator.init else {
            return Vec::new();
        };
        match &declarator.id {
            BindingPattern::BindingIdentifier(name) => {
                let place = Place::of(name.symbol_id());
                let mut found = self.members(sources, name.name.as_str(), &place, value);
                if self.is_length(sources, value) {
                    found.push(Found::Held(place));
                }
                found
            }
            BindingPattern::ObjectPattern(pattern) => {
                let names = self.names_in(sources, value);
                let holds = |name: &str| {
                    names.iter().any(|held| held == name)
                        || last_name(value)
                            .is_some_and(|owner| self.fields.contains(&(owner.to_string(), name.to_string())))
                };
                let taken = pattern
                    .properties
                    .iter()
                    .filter(|property| matches!(&property.key, PropertyKey::StaticIdentifier(key) if holds(&key.name)));
                let bound = taken.filter_map(|property| property.value.get_binding_identifier());
                bound.map(|name| Found::Held(Place::of(name.symbol_id()))).collect()
            }
            _ => Vec::new(),
        }
    }
}
