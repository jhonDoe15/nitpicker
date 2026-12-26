//! The values of a table: an object or a list whose entry a run picks, as in `TABLE[name]` or `Object.values(TABLE)`.
use super::super::many::{both, unknown};
use super::super::state::Part;
use super::super::{MAX_DEPTH, Reader, Texts};
use crate::typescript::knip::loaded_folders::paths::module::{key_name, literal};
use crate::typescript::knip::loaded_folders::paths::shape::is_frozen;
use crate::typescript::knip::loaded_folders::paths::text::Text;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    ArrayExpression, BindingPattern, CallExpression, ComputedMemberExpression, Expression, ObjectPropertyKind,
};
use oxc_semantic::SymbolId;

/// What is asked of each entry.
#[derive(Clone, Copy)]
pub(in super::super) enum Ask<'n> {
    Key,
    Value,
    Field(&'n str),
}

impl Ask<'_> {
    /// How the answer for a name is kept; `[` cannot start the name of a property that code spells with a dot.
    fn part(self) -> String {
        match self {
            Ask::Key => "[key]".to_string(),
            Ask::Value => "[value]".to_string(),
            Ask::Field(name) => format!("[value].{name}"),
        }
    }
}

/// The place in a list that a written number names.
fn place(key: &Expression) -> Option<usize> {
    match key.get_inner_expression() {
        Expression::NumericLiteral(number) if number.value >= 0.0 && number.value.fract() == 0.0 => {
            Some(number.value as usize)
        }
        _ => None,
    }
}

impl<'b> Reader<'_, 'b> {
    /// `owner[key]`: the property that a fixed key names, or any entry.
    pub(in super::super) fn picked(&self, member: &'b ComputedMemberExpression<'b>, depth: usize) -> Texts {
        match literal(&member.expression) {
            Some(key) => self.field(&member.object, &key, depth),
            None => match place(&member.expression).zip(self.lists(&member.object)) {
                Some((at, lists)) => {
                    let found = lists
                        .into_iter()
                        .filter_map(|list| list.elements.get(at)?.as_expression());
                    found
                        .map(|element| self.read(element, depth + 1))
                        .reduce(both)
                        .unwrap_or_default()
                }
                None => self.entries_of(&member.object, Ask::Value, depth),
            },
        }
    }

    /// The lists that `LIST` or `TABLE[key]` can stand for, when each is written out in this module and never changed.
    fn lists(&self, table: &'b Expression<'b>) -> Option<Vec<&'b ArrayExpression<'b>>> {
        let list = |value: &'b Expression<'b>| match self.constant_value(value)? {
            Expression::ArrayExpression(list) => list
                .elements
                .iter()
                .all(oxc_ast::ast::ArrayExpressionElement::is_expression)
                .then_some(&**list),
            _ => None,
        };
        let Expression::ComputedMemberExpression(member) = table.get_inner_expression() else {
            return list(table).map(|list| vec![list]);
        };
        let Expression::ObjectExpression(fields) = self.constant_value(&member.object)? else {
            return None;
        };
        let key = literal(&member.expression);
        let entries = fields.properties.iter().map(|property| match property {
            ObjectPropertyKind::ObjectProperty(property) => Some(property),
            ObjectPropertyKind::SpreadProperty(_) => None,
        });
        let entries: Vec<_> = entries.collect::<Option<_>>()?;
        let picked = entries
            .into_iter()
            .filter(|property| key.is_none() || key == key_name(&property.key));
        picked.map(|property| list(&property.value)).collect()
    }

    /// What an expression holds: the value itself, or the value of a constant that nothing changes.
    fn constant_value(&self, value: &'b Expression<'b>) -> Option<&'b Expression<'b>> {
        match value.get_inner_expression() {
            Expression::Identifier(name) => {
                let symbol = self.module.symbol(name)?;
                let made = self.module.constant(symbol)?;
                let steady = self.module.changes(symbol).next().is_none() && self.module.added(symbol).is_empty();
                steady.then(|| made.get_inner_expression())
            }
            Expression::CallExpression(call) if is_frozen(call) => call
                .arguments
                .first()?
                .as_expression()
                .map(oxc_ast::ast::Expression::get_inner_expression),
            other => Some(other),
        }
    }

    /// `Object.keys(table)`, `Object.values(table)`.
    pub(in super::super) fn listed_table(&self, call: &'b CallExpression<'b>, name: &str, depth: usize) -> Texts {
        let ask = if name == "values" { Ask::Value } else { Ask::Key };
        match call.arguments.first().and_then(|table| table.as_expression()) {
            Some(table) => self.entries_of(table, ask, depth),
            None => unknown(),
        }
    }

    /// The key or the value that `[key, value]` takes from an entry of `Object.entries(table)`.
    pub(in super::super) fn of_pair(
        &self,
        pattern: &BindingPattern<'b>,
        symbol: SymbolId,
        list: &'b Expression<'b>,
        depth: usize,
    ) -> Option<Texts> {
        let BindingPattern::ArrayPattern(pair) = pattern else {
            return None;
        };
        let Expression::CallExpression(call) = list.get_inner_expression() else {
            return None;
        };
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return None;
        };
        let is_object = matches!(&member.object, Expression::Identifier(owner) if owner.name == "Object");
        if !is_object || member.property.name != "entries" {
            return None;
        }
        let is_bound = |element: &Option<BindingPattern<'b>>| {
            let id = element.as_ref().and_then(|element| element.get_binding_identifier());
            id.is_some_and(|id| id.symbol_id.get() == Some(symbol))
        };
        let ask = if pair.elements.iter().position(is_bound)? == 0 {
            Ask::Key
        } else {
            Ask::Value
        };
        Some(self.entries_of(call.arguments.first()?.as_expression()?, ask, depth + 1))
    }

    pub(in super::super) fn entries_of(&self, table: &'b Expression<'b>, ask: Ask, depth: usize) -> Texts {
        if depth > MAX_DEPTH {
            return unknown();
        }
        match (table.get_inner_expression(), ask) {
            (Expression::ObjectExpression(fields), _) => {
                let found = fields.properties.iter().map(|property| match property {
                    ObjectPropertyKind::ObjectProperty(property) => match ask {
                        Ask::Key => key_name(&property.key).map_or_else(unknown, |key| vec![Text::fixed(key)]),
                        Ask::Value => self.read(&property.value, depth + 1),
                        Ask::Field(name) => self.field(&property.value, name, depth + 1),
                    },
                    ObjectPropertyKind::SpreadProperty(spread) => self.entries_of(&spread.argument, ask, depth + 1),
                });
                found.reduce(both).unwrap_or_default()
            }
            (Expression::CallExpression(call), _) if is_frozen(call) => {
                match call.arguments.first().and_then(|table| table.as_expression()) {
                    Some(table) => self.entries_of(table, ask, depth + 1),
                    None => unknown(),
                }
            }
            (Expression::Identifier(name), _) => match self.module.symbol(name) {
                Some(symbol) => self.entries_of_name(symbol, table, ask, depth),
                None => unknown(),
            },
            (_, Ask::Value) => self.read(table, depth + 1),
            (_, Ask::Field(name)) => self.entry(table, name, depth + 1),
            (_, Ask::Key) => unknown(),
        }
    }

    fn entries_of_name(&self, symbol: SymbolId, table: &'b Expression<'b>, ask: Ask, depth: usize) -> Texts {
        self.state.settled(Part::Property(symbol, ask.part()), || {
            if let Some(found) = self.of_import(symbol, |reader, value| reader.entries_of(value, ask, depth + 1)) {
                return found;
            }
            let id = self.module.semantic.scoping().symbol_declaration(symbol);
            let made = match self.module.kind(id) {
                AstKind::VariableDeclarator(declarator) if declarator.id.get_binding_identifier().is_some() => {
                    declarator.init.as_ref()
                }
                _ => None,
            };
            let is_table = made.is_some_and(|made| {
                matches!(
                    made.get_inner_expression(),
                    Expression::ObjectExpression(_) | Expression::CallExpression(_)
                )
            });
            match (made, ask) {
                (Some(made), _) if is_table && self.module.assignments(symbol).is_some_and(|set| set.is_empty()) => {
                    let set = match ask {
                        Ask::Value => self.changed(symbol, None, depth),
                        _ => Vec::new(),
                    };
                    set.into_iter().fold(self.entries_of(made, ask, depth + 1), both)
                }
                (_, Ask::Value) => self.name(symbol, depth + 1),
                (_, Ask::Field(name)) => self.entry(table, name, depth + 1),
                (_, Ask::Key) => unknown(),
            }
        })
    }
}
