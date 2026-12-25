//! Lists and values that the code writes out, so that they cannot grow.
use super::calls::Called;
use super::{Meaning, Typed, World};
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{From, Id, Item, Key, Kind, Literal, Module, Role, Symbol};
use std::collections::HashSet;

/// Methods that give no more elements than there were, or as many for each.
const KEEPS_SIZE: [&str; 16] = [
    "filter", "map", "flatMap", "flat", "sort", "toSorted", "reverse", "toReversed", "concat", "entries", "keys",
    "values", "fill", "slice", "splice", "with",
];
const MEMOS: [&str; 1] = ["useMemo"];

/// The places looked at so far, so that variables made from each other end.
pub type Seen = HashSet<(usize, Id)>;

fn number(code: &Module, id: Id) -> Option<f64> {
    match code.kind(id) {
        Kind::Literal(Literal::Number(value)) => Some(*value),
        Kind::Unary(inner) => number(code, *inner).map(|value| -value),
        _ => None,
    }
}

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
    pub fn number(&self, module: usize, id: Id) -> Option<f64> {
        if let Some(value) = number(&self.module(module), id) {
            return Some(value);
        }
        match self.meaning(module, id) {
            Meaning::Value(home, value) => number(&self.module(home), value),
            _ => None,
        }
    }

    pub fn is_few(&self, module: usize, id: Id) -> bool {
        self.few(module, id, &mut Seen::new())
    }

    fn few(&self, module: usize, id: Id, seen: &mut Seen) -> bool {
        if !self.step() {
            return false;
        }
        if !seen.insert((module, id)) {
            return true;
        }
        self.few_by_type(&self.type_of(module, id)) || self.few_written(module, id, seen)
    }

    /// The elements are among a few written values.
    fn few_by_type(&self, list: &Typed) -> bool {
        match &list.written {
            Type::Tuple(_) => true,
            Type::List(element) => match self.settled(list.module, element).written {
                Type::Enum => true,
                Type::Union(parts) => {
                    let written = |part: &Type| match self.settled(list.module, part).written {
                        Type::Literal | Type::Enum => true,
                        Type::Union(parts) => parts.iter().all(|part| *part == Type::Literal),
                        _ => false,
                    };
                    parts.iter().all(written)
                }
                Type::KeysOf(object) => !self.is_dictionary_type(&self.settled(list.module, &object)),
                _ => false,
            },
            _ => false,
        }
    }

    fn few_items(&self, module: usize, items: &[Item], seen: &mut Seen) -> bool {
        items.iter().all(|item| !item.spread || self.few(module, item.value, seen))
    }

    fn few_symbol(&self, module: usize, symbol: Symbol, seen: &mut Seen) -> bool {
        let code = self.module(module);
        let named = &code.symbols[symbol];
        if !named.assigned.is_empty() || self.is_written_into(module, symbol) {
            return false;
        }
        match (&named.role, named.sources.as_slice()) {
            (Role::Import(..), _) => match self.symbol_meaning(module, symbol) {
                Meaning::Value(home, value) => self.few(home, value, seen),
                _ => false,
            },
            (_, [only]) if only.path.is_empty() => match only.from {
                From::Value(id) => self.few(module, id, seen),
                _ => false,
            },
            _ => false,
        }
    }

    fn few_written(&self, module: usize, id: Id, seen: &mut Seen) -> bool {
        let code = self.module(module);
        match code.kind(id) {
            Kind::Array(items) => self.few_items(module, items, seen),
            Kind::Name(symbol) => self.few_symbol(module, *symbol, seen),
            Kind::Choice { yes, no, .. } => self.few(module, *yes, seen) && self.few(module, *no, seen),
            Kind::Logic { left, right, .. } => self.few(module, *left, seen) && self.few(module, *right, seen),
            Kind::Member { .. } => match self.meaning(module, id) {
                Meaning::Value(home, value) if (home, value) != (module, id) => self.few(home, value, seen),
                _ => false,
            },
            Kind::Call { given, .. } => self.few_call(module, id, given, seen),
            Kind::Literal(Literal::Text(_)) => true,
            _ => false,
        }
    }

    fn few_call(&self, module: usize, id: Id, given: &[Item], seen: &mut Seen) -> bool {
        let code = self.module(module);
        let first = given.first().map(|item| item.value);
        let named = |callee: Id| match code.kind(callee) {
            Kind::Name(symbol) => MEMOS.contains(&code.symbols[*symbol].name.as_str()),
            Kind::Member { name, .. } => MEMOS.contains(&name.as_str()),
            _ => false,
        };
        match self.called(module, id) {
            Called::Method { object, name } => {
                let numbers: Vec<f64> = given.iter().filter_map(|item| self.number(module, item.value)).collect();
                let cut = match numbers.as_slice() {
                    [only] => *only < 0.0,
                    [_, end] => *end > 0.0,
                    _ => false,
                };
                name == "slice" && cut
                    || name == "split" && self.is_fixed(module, object)
                    || KEEPS_SIZE.contains(&name.as_str())
                        && self.few(module, object, seen)
                        && (name != "concat" || given.iter().all(|item| self.few(module, item.value, seen)))
            }
            Called::Global { name, .. } => match (name.as_str(), first) {
                ("Object.keys" | "Object.values" | "Object.entries", Some(object)) => self.has_few_keys(module, object),
                ("Array", Some(size)) => given.len() > 1 || self.number(module, size).is_some(),
                ("Array.from", Some(from)) => match code.kind(from) {
                    Kind::Object(entries) => entries.iter().any(|(key, value)| {
                        matches!(key, Key::Name(name) if name == "length") && self.is_small(module, *value, seen)
                    }),
                    _ => self.few(module, from, seen),
                },
                ("Set" | "Map", Some(from)) => self.few(module, from, seen),
                ("Array.of", _) => self.few_items(module, given, seen),
                ("Object.freeze", Some(from)) => self.few(module, from, seen),
                _ => false,
            },
            Called::Unread => match code.kind(id) {
                Kind::Call { callee, .. } if named(*callee) => {
                    match first.map(|first| self.meaning(module, first)) {
                        Some(Meaning::Function(home, function)) => self
                            .module(home)
                            .answers(function)
                            .into_iter()
                            .all(|answer| self.few(home, answer, seen)),
                        _ => false,
                    }
                }
                _ => false,
            },
            Called::Project { module: home, function, .. } => {
                let answers = self.module(home).answers(function);
                !answers.is_empty() && answers.into_iter().all(|answer| self.few(home, answer, seen))
            }
            _ => false,
        }
    }

    /// A written number, or the length of a list with a few elements.
    fn is_small(&self, module: usize, id: Id, seen: &mut Seen) -> bool {
        if self.number(module, id).is_some() {
            return true;
        }
        match self.module(module).kind(id) {
            Kind::Member { object, name } if name == "length" || name == "size" => self.few(module, *object, seen),
            Kind::Call { given, .. } => match self.called(module, id) {
                Called::Global { name, .. } => {
                    name == "Math.min" && given.iter().any(|item| self.is_small(module, item.value, seen))
                }
                _ => false,
            },
            Kind::Binary { left, right, .. } => {
                self.is_small(module, *left, seen) && self.is_small(module, *right, seen)
            }
            _ => false,
        }
    }

    pub fn is_small_number(&self, module: usize, id: Id) -> bool {
        self.is_small(module, id, &mut Seen::new())
    }

    fn is_dictionary_type(&self, object: &Typed) -> bool {
        match &object.written {
            Type::Shape { index, .. } => index.is_some(),
            Type::Record(keys, _) => match self.settled(object.module, keys).written {
                Type::Plain => true,
                Type::Named(name, _) => name != "Record",
                Type::Unknown => true,
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether an object has a few written keys, or nothing says that it can have many.
    pub fn has_few_keys(&self, module: usize, object: Id) -> bool {
        let code = self.module(module);
        if let Kind::Logic { left, .. } = code.kind(object) {
            return self.has_few_keys(module, *left);
        }
        if self.is_dictionary_type(&self.type_of(module, object)) {
            return false;
        }
        let Kind::Name(symbol) = code.kind(object) else { return true };
        !code.symbols[*symbol].uses.iter().any(|used| {
            let above = code.parent(*used);
            let is_key = matches!(code.kind(above), Kind::Index { object, .. } if object == used);
            is_key && matches!(code.kind(code.parent(above)), Kind::Assign { target, .. } if *target == above)
        })
    }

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
