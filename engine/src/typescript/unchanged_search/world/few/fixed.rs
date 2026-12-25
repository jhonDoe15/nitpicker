//! Values that the code writes out in full.
use super::Seen;
use crate::typescript::unchanged_search::code::{From, Id, Kind, Module, Role, Symbol};
use crate::typescript::unchanged_search::world::calls::Called;
use crate::typescript::unchanged_search::world::{Meaning, World};

/// Nothing is in it yet, so other code may fill it.
fn is_empty(code: &Module, id: Id) -> bool {
    match code.kind(id) {
        Kind::Array(items) => items.is_empty(),
        Kind::Object(entries) => entries.is_empty(),
        Kind::Call { given, makes, .. } => *makes && given.is_empty(),
        _ => false,
    }
}

impl World {
    /// Whether a value is written out in the code, all of it.
    pub fn is_fixed(&self, module: usize, id: Id) -> bool {
        self.fixed(module, id, &mut Seen::new())
    }

    fn fixed(&self, module: usize, id: Id, seen: &mut Seen) -> bool {
        let code = self.module(module);
        if !self.step() {
            return false;
        }
        if !seen.insert((module, id)) {
            return true;
        }
        match code.kind(id) {
            Kind::Literal(_) | Kind::Function(_) | Kind::Class(_) | Kind::Element { .. } => true,
            Kind::Array(items) => items.iter().all(|item| self.fixed(module, item.value, seen)),
            Kind::Object(entries) => entries.iter().all(|(_, value)| self.fixed(module, *value, seen)),
            Kind::Template(parts) => parts.iter().all(|part| self.fixed(module, *part, seen)),
            Kind::Member { object, .. } => self.fixed(module, *object, seen),
            Kind::Index { object, .. } => self.fixed(module, *object, seen),
            Kind::Binary { left, right, .. } | Kind::Logic { left, right, .. } => {
                self.fixed(module, *left, seen) && self.fixed(module, *right, seen)
            }
            Kind::Choice { yes, no, .. } => self.fixed(module, *yes, seen) && self.fixed(module, *no, seen),
            Kind::Name(symbol) => self.fixed_symbol(module, *symbol, seen),
            Kind::Call { given, .. } => match self.called(module, id) {
                Called::Method { object, .. } => {
                    self.fixed(module, object, seen) && given.iter().all(|item| self.fixed(module, item.value, seen))
                }
                Called::Global { .. } => given.iter().all(|item| self.fixed(module, item.value, seen)),
                Called::Project { module: home, function, .. } => {
                    let answers = self.module(home).answers(function);
                    !answers.is_empty() && answers.into_iter().all(|answer| self.fixed(home, answer, seen))
                }
                _ => false,
            },
            _ => false,
        }
    }

    pub fn is_fixed_symbol(&self, module: usize, symbol: Symbol) -> bool {
        self.fixed_symbol(module, symbol, &mut Seen::new())
    }

    fn fixed_symbol(&self, module: usize, symbol: Symbol, seen: &mut Seen) -> bool {
        let code = self.module(module);
        let named = &code.symbols[symbol];
        if !named.assigned.is_empty() || self.is_written_into(module, symbol) {
            return false;
        }
        match (&named.role, named.sources.as_slice()) {
            (Role::Import(..), _) => match self.symbol_meaning(module, symbol) {
                Meaning::Value(home, value) => !is_empty(&self.module(home), value) && self.fixed(home, value, seen),
                Meaning::Function(..) => true,
                _ => false,
            },
            (Role::Function(_) | Role::Class(_) | Role::Enum, _) => true,
            (_, [only]) => match only.from {
                From::Value(value) => !is_empty(&code, value) && self.fixed(module, value, seen),
                From::Element(list) => self.fixed(module, list, seen),
                _ => false,
            },
            _ => false,
        }
    }
}
