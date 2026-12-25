//! What a property of an object, a class or the entry of a folder holds.
use super::super::module::key_name;
use super::super::shape::{is_deep, property};
use super::super::text::{Slot, Text};
use super::calls::{READ_FOLDER, SAME_ENTRIES};
use super::many::{both, each, unknown};
use super::{Reader, Texts};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, AssignmentTarget, BindingPattern, CallExpression, Class, Expression,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use oxc_syntax::operator::AssignmentOperator;

const MAX_STEPS: usize = 16;

/// The property that `this.name` or `this.#name` names.
fn own_name(target: &AssignmentTarget) -> Option<String> {
    match target {
        AssignmentTarget::StaticMemberExpression(member) if matches!(member.object, Expression::ThisExpression(_)) => {
            Some(member.property.name.to_string())
        }
        AssignmentTarget::PrivateFieldExpression(member) if matches!(member.object, Expression::ThisExpression(_)) => {
            Some(format!("#{}", member.field.name))
        }
        _ => None,
    }
}

impl<'b> Reader<'_, 'b> {
    /// The property `name` of the object that `owner` is.
    pub(super) fn field(&self, owner: &'b Expression<'b>, name: &str, depth: usize) -> Texts {
        match owner.get_inner_expression() {
            Expression::ThisExpression(this) => match self.module.class_around(this.node_id.get()) {
                Some(class) => self.class_field(class, name, depth),
                None => unknown(),
            },
            Expression::ObjectExpression(fields) => {
                property(fields, name).map_or_else(unknown, |value| self.read(value, depth + 1))
            }
            Expression::Identifier(owner) => match self.module.symbol(owner) {
                Some(symbol) => self.field_of(symbol, name, depth),
                None => unknown(),
            },
            _ => unknown(),
        }
    }

    fn field_of(&self, symbol: SymbolId, name: &str, depth: usize) -> Texts {
        if depth > super::MAX_DEPTH || self.module.semantic.scoping().symbol_is_mutated(symbol) {
            return unknown();
        }
        let id = self.module.semantic.scoping().symbol_declaration(symbol);
        match self.module.kind(id) {
            AstKind::Class(class) => self.class_field(class, name, depth),
            AstKind::VariableDeclarator(declarator) if declarator.id.get_binding_identifier().is_some() => {
                match (self.looped(id), &declarator.init) {
                    (Some(list), _) => self.entry(list, name, depth),
                    (None, Some(value)) => self.field(value, name, depth + 1),
                    _ => unknown(),
                }
            }
            AstKind::FormalParameter(parameter) => {
                let Some((function, index)) = self.position(id, parameter) else {
                    return unknown();
                };
                if parameter.pattern.get_binding_identifier().is_none() {
                    return unknown();
                }
                match self.entries(function, index) {
                    Some(list) => self.entry(list, name, depth),
                    None => vec![Text::given(Slot {
                        function: self.module.kind(function).span().start,
                        index,
                        key: Some(name.to_string()),
                    })],
                }
            }
            _ => unknown(),
        }
    }

    /// What the class sets the field to: where it is declared, in a parameter of the constructor, or by `this.name =`.
    fn class_field(&self, class: &'b Class<'b>, name: &str, depth: usize) -> Texts {
        let is_own = |id: NodeId| self.module.class_around(id).is_some_and(|around| around.span == class.span);
        let values = self.module.within(class.span).filter(|(id, _)| is_own(*id)).filter_map(|(_, kind)| match kind {
            AstKind::PropertyDefinition(field) if key_name(&field.key).as_deref() == Some(name) => {
                field.value.as_ref().map(|value| self.read(value, depth + 1))
            }
            AstKind::AssignmentExpression(set)
                if set.operator == AssignmentOperator::Assign && own_name(&set.left).as_deref() == Some(name) =>
            {
                Some(self.read(&set.right, depth + 1))
            }
            AstKind::FormalParameter(parameter) if parameter.accessibility.is_some() || parameter.readonly => {
                let bound = parameter.pattern.get_binding_identifier().filter(|bound| bound.name == name)?;
                Some(self.name(bound.symbol_id.get()?, depth + 1))
            }
            _ => None,
        });
        let found = values.reduce(both);
        found.unwrap_or_else(|| match class.heritage.as_ref().map(|above| above.expression.get_inner_expression()) {
            Some(Expression::Identifier(above)) => {
                self.module.symbol(above).map_or_else(unknown, |symbol| self.field_of(symbol, name, depth + 1))
            }
            _ => unknown(),
        })
    }

    /// The property `name` of each entry of a list.
    pub(super) fn entry(&self, list: &'b Expression<'b>, name: &str, depth: usize) -> Texts {
        if matches!(name, "parentPath" | "path")
            && let Some(call) = self.listing(list)
            && let Some(folder) = call.arguments.first().and_then(Argument::as_expression)
        {
            let folders = self.read(folder, depth + 1);
            let below = vec![Text::unknown_path()];
            return if is_deep(call) { each(folders, &below, |one, other| one.joined(other, false)) } else { folders };
        }
        let list = match list.get_inner_expression() {
            Expression::Identifier(list) => self.module.initializer(list).map(Expression::get_inner_expression),
            other => Some(other),
        };
        let Some(Expression::ArrayExpression(list)) = list else {
            return unknown();
        };
        let values = list.elements.iter().map(|element| match element {
            ArrayExpressionElement::SpreadElement(_) => unknown(),
            other => other.as_expression().map_or_else(unknown, |value| self.field(value, name, depth + 1)),
        });
        values.reduce(both).unwrap_or_default()
    }

    /// The call that reads a folder and answers with the list.
    fn listing(&self, list: &'b Expression<'b>) -> Option<&'b CallExpression<'b>> {
        let mut next = list;
        for _ in 0..MAX_STEPS {
            next = match next.get_inner_expression() {
                Expression::AwaitExpression(awaited) => &awaited.argument,
                Expression::Identifier(name) => match self.module.initializer(name) {
                    Some(value) => value,
                    None => return self.answered_to(self.module.symbol(name)?),
                },
                Expression::CallExpression(call) => match call.callee.get_inner_expression() {
                    Expression::Identifier(callee) if READ_FOLDER.contains(&callee.name.as_str()) => {
                        return Some(call);
                    }
                    Expression::StaticMemberExpression(member) => match member.property.name.as_str() {
                        name if READ_FOLDER.contains(&name) => return Some(call),
                        name if SAME_ENTRIES.contains(&name) => &member.object,
                        _ => return None,
                    },
                    _ => return None,
                },
                _ => return None,
            };
        }
        None
    }

    /// The call `readdir(folder, (error, files) => ..)` whose files the parameter is.
    fn answered_to(&self, symbol: SymbolId) -> Option<&'b CallExpression<'b>> {
        let id = self.module.semantic.scoping().symbol_declaration(symbol);
        let AstKind::FormalParameter(parameter) = self.module.kind(id) else {
            return None;
        };
        let (function, index) = self.position(id, parameter)?;
        let AstKind::CallExpression(call) = self.module.above(function).1 else {
            return None;
        };
        let is_reading = match call.callee.get_inner_expression() {
            Expression::Identifier(callee) => callee.name == "readdir",
            Expression::StaticMemberExpression(member) => member.property.name == "readdir",
            _ => false,
        };
        (is_reading && index == 1).then_some(call)
    }

    /// The key under which a name takes an object apart.
    pub(super) fn key_of(&self, pattern: &BindingPattern<'b>, symbol: SymbolId) -> Option<String> {
        let BindingPattern::ObjectPattern(pattern) = pattern else {
            return None;
        };
        let property = pattern.properties.iter().find(|property| {
            property.value.get_binding_identifier().is_some_and(|bound| bound.symbol_id.get() == Some(symbol))
        })?;
        key_name(&property.key)
    }
}
