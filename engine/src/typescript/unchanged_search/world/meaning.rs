//! What an expression stands for when the code shows it: a function, a class, a module or a written value.
use super::{Target, World};
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{From, FunctionId, Id, Key, Kind, Role, Symbol};

const MAX_ALIASES: usize = 12;
/// Calls that give back the function they are handed.
const KEEPS_FUNCTION: [&str; 2] = ["useCallback", "useEffectEvent"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meaning {
    Function(usize, FunctionId),
    Class(usize, usize),
    Space(usize),
    Value(usize, Id),
    Library,
    Unknown,
}

impl World {
    pub fn meaning(&self, module: usize, id: Id) -> Meaning {
        self.meant(module, id, 0)
    }

    pub fn symbol_meaning(&self, module: usize, symbol: Symbol) -> Meaning {
        self.named(module, symbol, 0)
    }

    fn target(&self, target: Option<&Target>, links: usize) -> Meaning {
        match target {
            Some(Target::Symbol(module, symbol)) => self.named(*module, *symbol, links + 1),
            Some(Target::Value(module, id)) => self.meant(*module, *id, links + 1),
            Some(Target::Space(module)) => Meaning::Space(*module),
            Some(Target::Library) => Meaning::Library,
            None => Meaning::Unknown,
        }
    }

    fn named(&self, module: usize, symbol: Symbol, links: usize) -> Meaning {
        let code = self.module(module);
        let named = &code.symbols[symbol];
        if links > MAX_ALIASES || !named.assigned.is_empty() {
            return Meaning::Unknown;
        }
        match &named.role {
            Role::Function(function) => Meaning::Function(module, *function),
            Role::Class(class) => Meaning::Class(module, *class),
            Role::Import(source, name) => self.target(self.import(module, source, name.as_deref()).as_ref(), links),
            Role::Variable => match named.sources.as_slice() {
                [only] if only.path.is_empty() => match only.from {
                    From::Value(id) => self.meant(module, id, links + 1),
                    _ => Meaning::Unknown,
                },
                _ => Meaning::Unknown,
            },
            Role::Enum => Meaning::Unknown,
        }
    }

    fn meant(&self, module: usize, id: Id, links: usize) -> Meaning {
        let code = self.module(module);
        if links > MAX_ALIASES || !self.step() {
            return Meaning::Unknown;
        }
        match code.kind(id) {
            Kind::Function(function) => Meaning::Function(module, *function),
            Kind::Class(class) => Meaning::Class(module, *class),
            Kind::Name(symbol) => self.named(module, *symbol, links),
            Kind::Literal(_) | Kind::Object(_) | Kind::Array(_) => Meaning::Value(module, id),
            Kind::Member { object, name } => self.member(module, *object, name, links),
            Kind::Call {
                callee,
                given,
                makes: false,
            } => {
                let named = match code.kind(*callee) {
                    Kind::Member { name, .. } => Some(name.as_str()),
                    Kind::Name(symbol) => Some(code.symbols[*symbol].name.as_str()),
                    _ => None,
                };
                match given
                    .first()
                    .filter(|_| named.is_some_and(|name| KEEPS_FUNCTION.contains(&name)))
                {
                    Some(first) => self.meant(module, first.value, links + 1),
                    None => Meaning::Value(module, id),
                }
            }
            _ => Meaning::Value(module, id),
        }
    }

    pub fn method(&self, module: usize, class: usize, name: &str) -> Option<FunctionId> {
        let code = self.module(module);
        let mut found = code.classes[class].methods.iter().filter(|(known, _)| known == name);
        match (found.next(), found.next()) {
            (Some((_, function)), None) => (!code.replaces(name) && !code.overrides(class, name)).then_some(*function),
            _ => None,
        }
    }

    /// The getters and setters of a class that a member stands for.
    pub fn accessors(&self, module: usize, object: Id, name: &str) -> Vec<(usize, FunctionId)> {
        let owner = self.type_of(module, object);
        let Type::Instance(class) = owner.written else {
            return Vec::new();
        };
        let code = self.module(owner.module);
        let named = code.classes[class].accessors.iter().filter(|(known, _)| known == name);
        named.map(|(_, function)| (owner.module, *function)).collect()
    }

    fn member(&self, module: usize, object: Id, name: &str, links: usize) -> Meaning {
        let code = self.module(module);
        if matches!(code.kind(object), Kind::This) {
            let class = self.class_at(module, object);
            let method = class.and_then(|class| self.method(module, class, name));
            return method.map_or(Meaning::Unknown, |function| Meaning::Function(module, function));
        }
        match self.meant(module, object, links + 1) {
            Meaning::Space(other) => return self.target(self.exported(other, name, 0).as_ref(), links),
            Meaning::Library => return Meaning::Library,
            Meaning::Value(other, value) => {
                let holder = self.module(other);
                if let Kind::Object(entries) = holder.kind(value) {
                    let plain = entries.iter().all(|(key, _)| matches!(key, Key::Name(_)));
                    let mut named = entries
                        .iter()
                        .filter(|(key, _)| matches!(key, Key::Name(known) if known == name));
                    let changed = code
                        .base(object)
                        .is_some_and(|symbol| self.is_written_into(module, symbol));
                    return match named.next() {
                        Some((_, value)) if plain && !changed => self.meant(other, *value, links + 1),
                        _ => Meaning::Unknown,
                    };
                }
            }
            _ => {}
        }
        let owner = self.type_of(module, object);
        if let Type::Instance(class) = owner.written
            && let Some(function) = self.method(owner.module, class, name)
        {
            return Meaning::Function(owner.module, function);
        }
        Meaning::Unknown
    }

    /// The class whose `this` a piece of code sees.
    pub fn class_at(&self, module: usize, id: Id) -> Option<usize> {
        let code = self.module(module);
        let mut above = code.above(id).filter_map(|above| match code.kind(above) {
            Kind::Function(function) => Some(code.function(*function)),
            _ => None,
        });
        above
            .find(|function| !function.is_arrow || function.class.is_some())
            .and_then(|function| function.class)
    }

    /// Whether something is put into, set in or removed from the value of a variable in its own module.
    pub fn is_written_into(&self, module: usize, symbol: Symbol) -> bool {
        let code = self.module(module);
        code.symbols[symbol].uses.iter().any(|used| {
            let mut at = *used;
            loop {
                let Some(above) = code.above(at).next() else {
                    return false;
                };
                match code.kind(above) {
                    Kind::Member { .. } => at = above,
                    Kind::Index { object, .. } if *object == at => at = above,
                    Kind::Assign { target, .. } => return *target == at && at != *used,
                    Kind::Step(_) | Kind::Delete(_) => return at != *used,
                    Kind::Call { callee, given, .. } => {
                        let assigned = given.first().is_some_and(|first| first.value == at)
                            && matches!(code.kind(*callee), Kind::Member { name, .. } if name == "assign");
                        let changed = *callee == at
                            && matches!(code.kind(at), Kind::Member { name, .. } if super::calls::changes(name));
                        return assigned || changed;
                    }
                    _ => return false,
                }
            }
        })
    }
}
