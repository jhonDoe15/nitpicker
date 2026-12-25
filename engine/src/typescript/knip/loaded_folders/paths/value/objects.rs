//! What a property of an object, a class or the entry of a folder holds.
use super::super::changes::Fields;
use super::super::module::{key_name, literal};
use super::super::shape::{is_deep, is_frozen, property};
use super::super::text::{Slot, Text};
use super::calls::{READ_FOLDER, SAME_ENTRIES};
use super::entries::tables::Ask;
use super::many::{both, each, unknown};
use super::state::Part;
use super::{Reader, Texts};
use oxc_ast::AstKind;
use oxc_ast::ast::{Argument, ArrayExpressionElement, BindingPattern, CallExpression, Class, Expression};
use oxc_semantic::SymbolId;
use oxc_span::GetSpan;

const MAX_STEPS: usize = 16;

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
            Expression::ComputedMemberExpression(member) if literal(&member.expression).is_none() => {
                self.entries_of(&member.object, Ask::Field(name), depth + 1)
            }
            Expression::CallExpression(call) if is_frozen(call) => match call.arguments.first() {
                Some(Argument::ObjectExpression(fields)) => {
                    property(fields, name).map_or_else(unknown, |value| self.read(value, depth + 1))
                }
                _ => unknown(),
            },
            Expression::Identifier(owner) => match self.module.symbol(owner) {
                Some(symbol) => self.field_of(symbol, name, depth),
                None => unknown(),
            },
            _ => unknown(),
        }
    }

    fn field_of(&self, symbol: SymbolId, name: &str, depth: usize) -> Texts {
        self.state.settled(Part::Property(symbol, name.to_string()), || {
            self.changed(symbol, Some(name), depth)
                .into_iter()
                .fold(self.made_with(symbol, name, depth), both)
        })
    }

    /// What the property is when the object is made.
    fn made_with(&self, symbol: SymbolId, name: &str, depth: usize) -> Texts {
        if depth > super::MAX_DEPTH || self.module.semantic.scoping().symbol_is_mutated(symbol) {
            return unknown();
        }
        if let Some(found) = self.of_import(symbol, |reader, value| reader.field(value, name, depth + 1)) {
            return found;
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

    /// What the module sets the field to: where it is declared, in a parameter of the constructor, by `this.name =`, or
    /// from outside the class.
    fn class_field(&self, class: &'b Class<'b>, name: &str, depth: usize) -> Texts {
        let field = (class.span.start, name.to_string());
        self.state.settled(Part::Field(field.clone()), || {
            let fields = self.fields.get_or_init(|| Fields::of(self.module));
            let own = fields.values(&field).iter().map(|value| self.known(*value, depth));
            let given = fields
                .parameters
                .get(&field)
                .map(|symbol| self.name(*symbol, depth + 1));
            let found = own
                .chain(given)
                .reduce(both)
                .unwrap_or_else(|| self.inherited(class, name, depth));
            fields
                .outside(name)
                .iter()
                .map(|value| self.known(*value, depth))
                .fold(found, both)
        })
    }

    fn inherited(&self, class: &'b Class<'b>, name: &str, depth: usize) -> Texts {
        match class
            .heritage
            .as_ref()
            .map(|above| above.expression.get_inner_expression())
        {
            Some(Expression::Identifier(above)) => self
                .module
                .symbol(above)
                .map_or_else(unknown, |symbol| self.field_of(symbol, name, depth + 1)),
            _ => unknown(),
        }
    }

    /// The property `name` of each entry of a list.
    pub(super) fn entry(&self, list: &'b Expression<'b>, name: &str, depth: usize) -> Texts {
        if matches!(name, "parentPath" | "path")
            && let Some(call) = self.listing(list)
            && let Some(folder) = call.arguments.first().and_then(Argument::as_expression)
        {
            let folders = self.read(folder, depth + 1);
            let below = vec![Text::unknown_path()];
            return if is_deep(call) {
                each(folders, &below, |one, other| one.joined(other, false))
            } else {
                folders
            };
        }
        let of_entry = |value: &'b Expression<'b>| self.field(value, name, depth + 1);
        let (made, later) = match list.get_inner_expression() {
            Expression::Identifier(list) => {
                let Some(symbol) = self.module.symbol(list) else {
                    return unknown();
                };
                let changes = self.module.changes(symbol).filter(|change| change.is_of(None));
                let added = self.module.added(symbol).into_iter().map(of_entry);
                let set = changes.map(|change| change.value.map_or_else(unknown, of_entry));
                (self.module.initializer(list), added.chain(set).collect::<Vec<_>>())
            }
            _ => (Some(list), Vec::new()),
        };
        let Some(Expression::ArrayExpression(list)) = made.map(Expression::get_inner_expression) else {
            return unknown();
        };
        let values = list.elements.iter().map(|element| match element {
            ArrayExpressionElement::SpreadElement(_) => unknown(),
            other => other.as_expression().map_or_else(unknown, of_entry),
        });
        values.chain(later).reduce(both).unwrap_or_default()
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
            property
                .value
                .get_binding_identifier()
                .is_some_and(|bound| bound.symbol_id.get() == Some(symbol))
        })?;
        key_name(&property.key)
    }
}
