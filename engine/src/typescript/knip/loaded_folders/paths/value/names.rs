//! What a name of the module holds.
use super::super::module::Function;
use super::super::text::{Slot, Text};
use super::many::{both, unknown};
use super::state::Part;
use super::{PATH_MODULES, Reader, Texts};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, FormalParameter};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

const PER_ENTRY: [&str; 9] = [
    "map", "forEach", "flatMap", "filter", "some", "every", "find", "then", "reduce",
];

impl<'b> Reader<'_, 'b> {
    pub(super) fn name(&self, symbol: SymbolId, depth: usize) -> Texts {
        self.state.settled(Part::Name(symbol), || self.bound(symbol, depth))
    }

    fn bound(&self, symbol: SymbolId, depth: usize) -> Texts {
        if self
            .module
            .imported_symbol(symbol)
            .is_some_and(|(source, name)| is_separator(&source, &name))
        {
            return vec![Text::fixed("/")];
        }
        if let Some(found) = self.of_import(symbol, |reader, value| reader.read(value, depth + 1)) {
            return found;
        }
        let Some(assigned) = self.module.assignments(symbol) else {
            return unknown();
        };
        let id = self.module.semantic.scoping().symbol_declaration(symbol);
        match self.module.kind(id) {
            AstKind::VariableDeclarator(declarator) => {
                let looped = self.looped(id);
                if let Some(texts) = looped.and_then(|list| self.of_pair(&declarator.id, symbol, list, depth)) {
                    return texts;
                }
                if declarator.id.get_binding_identifier().is_none() {
                    return match (Self::key_of(&declarator.id, symbol), looped, &declarator.init) {
                        (Some(key), Some(list), _) if assigned.is_empty() => self.entry(list, &key, depth),
                        (Some(key), None, Some(value)) if assigned.is_empty() => self.field(value, &key, depth),
                        _ => unknown(),
                    };
                }
                let declared = looped.or(declarator.init.as_ref());
                let values = declared.into_iter().chain(assigned).chain(self.module.added(symbol));
                let found = values.map(|value| self.read(value, depth));
                found
                    .chain(self.changed(symbol, None, depth))
                    .reduce(both)
                    .unwrap_or_else(unknown)
            }
            AstKind::FormalParameter(parameter) if assigned.is_empty() => {
                let added = self
                    .module
                    .added(symbol)
                    .into_iter()
                    .map(|value| self.read(value, depth));
                added
                    .chain(self.changed(symbol, None, depth))
                    .fold(self.parameter(id, parameter, symbol, depth), both)
            }
            _ => unknown(),
        }
    }

    /// What the code sets entries of a list to, or the property `name` of an object.
    pub(super) fn changed(&self, symbol: SymbolId, name: Option<&str>, depth: usize) -> Vec<Texts> {
        let changes = self.module.changes(symbol).filter(|change| change.is_of(name));
        changes.map(|change| self.known(change.value, depth)).collect()
    }

    pub(super) fn known(&self, value: Option<&'b Expression<'b>>, depth: usize) -> Texts {
        value.map_or_else(unknown, |value| self.read(value, depth + 1))
    }

    /// The list that a `for (const name of list)` goes through, by the declaration of the name.
    pub(super) fn looped(&self, declarator: NodeId) -> Option<&'b Expression<'b>> {
        match self.module.kind(self.module.parent(self.module.parent(declarator))) {
            AstKind::ForOfStatement(each) => Some(&each.right),
            _ => None,
        }
    }

    /// The function that has the parameter, and which one it is.
    pub(super) fn position(&self, id: NodeId, parameter: &FormalParameter) -> Option<(NodeId, usize)> {
        let above = self.module.function(id)?;
        let function = Function::of(self.module.kind(above))?;
        Some((
            above,
            function
                .params()
                .items
                .iter()
                .position(|item| item.span == parameter.span)?,
        ))
    }

    fn parameter(&self, id: NodeId, parameter: &'b FormalParameter<'b>, symbol: SymbolId, depth: usize) -> Texts {
        let Some((function, index)) = self.position(id, parameter) else {
            return unknown();
        };
        let list = self.entries(function, index);
        if let Some(texts) = list.and_then(|list| self.of_pair(&parameter.pattern, symbol, list, depth)) {
            return texts;
        }
        let is_plain = parameter.pattern.get_binding_identifier().is_some();
        let key = Self::key_of(&parameter.pattern, symbol);
        if !is_plain && key.is_none() {
            return unknown();
        }
        if let Some(entries) = list {
            return match &key {
                Some(key) => self.entry(entries, key, depth),
                None => self.read(entries, depth),
            };
        }
        let given = vec![Text::given(Slot {
            function: self.module.kind(function).span().start,
            index,
            key,
        })];
        match parameter.initializer.as_ref().filter(|_| is_plain) {
            Some(default) => both(given, self.read(default, depth)),
            None => given,
        }
    }

    /// The list whose entries a callback gets in turn.
    pub(super) fn entries(&self, function: NodeId, index: usize) -> Option<&'b Expression<'b>> {
        let (_, AstKind::CallExpression(call)) = self.module.above(function) else {
            return None;
        };
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return None;
        };
        let name = member.property.name.as_str();
        let is_callback = call
            .arguments
            .first()?
            .span()
            .contains_inclusive(self.module.kind(function).span());
        let position = usize::from(name == "reduce");
        (is_callback && PER_ENTRY.contains(&name) && index == position).then_some(&member.object)
    }
}

pub(super) fn is_separator(source: &str, name: &str) -> bool {
    PATH_MODULES.contains(&source) && name == "sep"
}
