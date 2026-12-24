//! What holds a length from the data: variables by their symbol, members of `this` by their class, other members by
//! their name, and the functions that return one.
use super::super::sources::{Place, Sources};
use super::length::{Lengths, is_measure};
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression, ObjectPropertyKind, PropertyKey, VariableDeclarator};
use oxc_semantic::NodeId;
use oxc_syntax::operator::AssignmentOperator;

const PASSES: usize = 5;

enum Found {
    Held(Place),
    Field(String),
    Returned(NodeId),
}

impl Lengths {
    pub fn of(sources: &Sources, text: &str) -> Lengths {
        let header = text.to_ascii_lowercase().contains("content-length");
        let mut lengths = Lengths { header, ..Lengths::default() };
        for _ in 0..PASSES {
            let found: Vec<Found> =
                sources.nodes.semantic.nodes().iter().flat_map(|node| lengths.found(sources, node.id())).collect();
            let before = lengths.count();
            for each in found {
                match each {
                    Found::Held(place) => lengths.held.insert(place),
                    Found::Field(name) => lengths.fields.insert(name),
                    Found::Returned(function) => lengths.returns.insert(function),
                };
            }
            if before == lengths.count() {
                break;
            }
        }
        lengths
    }

    fn count(&self) -> usize {
        self.held.len() + self.fields.len() + self.returns.len()
    }

    /// What one node shows to hold a length.
    fn found<'b>(&self, sources: &Sources<'b>, id: NodeId) -> Vec<Found> {
        match sources.kind(id) {
            AstKind::VariableDeclarator(declarator) => self.declared(sources, declarator),
            AstKind::AssignmentExpression(set) if set.operator == AssignmentOperator::Assign => {
                let Some(place) = sources.target(&set.left) else { return Vec::new() };
                let mut found = self.measured(sources, &place, &set.right);
                if self.is_length(sources, &set.right) {
                    found.push(match &set.left {
                        AssignmentTarget::StaticMemberExpression(member)
                            if !matches!(member.object, Expression::ThisExpression(_)) =>
                        {
                            Found::Field(member.property.name.to_string())
                        }
                        _ => Found::Held(place),
                    });
                }
                found
            }
            AstKind::ObjectProperty(property) => match &property.key {
                PropertyKey::StaticIdentifier(key)
                    if !is_measure(&key.name) && self.is_length(sources, &property.value) =>
                {
                    vec![Found::Field(key.name.to_string())]
                }
                _ => Vec::new(),
            },
            AstKind::CallExpression(call) => {
                let Some(function) = sources.function_of(&call.callee) else { return Vec::new() };
                let passed = call.arguments.iter().enumerate().filter(|(_, argument)| {
                    argument.as_expression().is_some_and(|argument| self.is_length(sources, argument))
                });
                passed.filter_map(|(at, _)| parameter(sources, function, at)).map(Found::Held).collect()
            }
            AstKind::ReturnStatement(leave) => {
                let value = leave.argument.as_ref();
                let returned = value.is_some_and(|value| self.is_length(sources, value));
                sources.function_around(id).filter(|_| returned).map(Found::Returned).into_iter().collect()
            }
            AstKind::ArrowFunctionExpression(arrow) => {
                let returned = arrow.get_expression().is_some_and(|value| self.is_length(sources, value));
                returned.then_some(Found::Returned(id)).into_iter().collect()
            }
            _ => Vec::new(),
        }
    }

    fn declared<'b>(&self, sources: &Sources<'b>, declarator: &'b VariableDeclarator<'b>) -> Vec<Found> {
        match &declarator.id {
            BindingPattern::BindingIdentifier(name) => {
                let Some(value) = &declarator.init else { return Vec::new() };
                let place = Place::of(name.symbol_id());
                let mut found = self.measured(sources, &place, value);
                if self.is_length(sources, value) {
                    found.push(Found::Held(place));
                }
                found
            }
            BindingPattern::ObjectPattern(pattern) => {
                let taken = pattern.properties.iter().filter(|property| self.names_field(&property.key));
                let bound = taken.filter_map(|property| property.value.get_binding_identifier());
                bound.map(|name| Found::Held(Place::of(name.symbol_id()))).collect()
            }
            _ => Vec::new(),
        }
    }

    fn names_field(&self, key: &PropertyKey) -> bool {
        let PropertyKey::StaticIdentifier(key) = key else { return false };
        self.fields.contains(key.name.as_str())
    }

    /// `state.length`, where `state` is set to an object whose `length` is a length from the data.
    fn measured<'b>(&self, sources: &Sources<'b>, place: &Place, value: &'b Expression<'b>) -> Vec<Found> {
        let Expression::ObjectExpression(object) = value.get_inner_expression() else { return Vec::new() };
        let lengths = object.properties.iter().filter_map(|property| {
            let ObjectPropertyKind::ObjectProperty(property) = property else { return None };
            let PropertyKey::StaticIdentifier(key) = &property.key else { return None };
            let held = is_measure(&key.name) && self.is_length(sources, &property.value);
            held.then(|| Found::Held(place.with(&key.name)))
        });
        lengths.collect()
    }
}

fn parameter(sources: &Sources, function: NodeId, at: usize) -> Option<Place> {
    let parameters = match sources.kind(function) {
        AstKind::Function(function) => &function.params,
        AstKind::ArrowFunctionExpression(arrow) => &arrow.params,
        _ => return None,
    };
    let name = parameters.items.get(at)?.pattern.get_binding_identifier()?;
    Some(Place::of(name.symbol_id()))
}
