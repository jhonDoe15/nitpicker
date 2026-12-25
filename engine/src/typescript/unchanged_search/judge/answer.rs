//! Whether all turns of a loop can use one answer: nothing changes it, and nothing keeps it.
use super::Judge;
use super::loops::Turn;
use crate::typescript::unchanged_search::code::types::Type;
use crate::typescript::unchanged_search::code::{From, FunctionId, Id, Item, Kind, Operator, Symbol, Turns};
use crate::typescript::unchanged_search::world::calls::{Called, changes, fills, runs_for_each};
use std::collections::HashSet;

/// Methods whose callback only says yes or no, or which comes first.
const TESTS: [&str; 11] = [
    "filter",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "sort",
    "toSorted",
    "forEach",
    "Boolean",
];

/// How many functions an answer is followed into.
const MAX_DEPTH: usize = 6;

/// Follows an answer through one function of a module.
struct Uses<'j, 'f> {
    judge: &'j Judge<'f>,
    module: usize,
    /// Variables declared outside this code keep what they are given.
    region: Id,
    /// The function that may give the answer back to its caller.
    giver: Option<FunctionId>,
    is_given_back: bool,
    seen: HashSet<Symbol>,
}

impl Judge<'_> {
    pub fn can_share(&self, call: Id, turn: &Turn) -> bool {
        let mut uses = Uses {
            judge: self,
            module: 0,
            region: turn.node,
            giver: None,
            is_given_back: false,
            seen: HashSet::new(),
        };
        uses.is_read(call)
    }

    /// Whether a function only reads a parameter, and whether it may give it back.
    fn only_reads(&self, module: usize, function: FunctionId, index: usize) -> Option<bool> {
        let parameter = (module, function, index);
        if self.followed.borrow().contains(&parameter) {
            return Some(false);
        }
        if self.followed.borrow().len() >= MAX_DEPTH {
            return None;
        }
        self.followed.borrow_mut().push(parameter);
        let found = self.followed_in(module, function, index);
        self.followed.borrow_mut().pop();
        found
    }

    fn followed_in(&self, module: usize, function: FunctionId, index: usize) -> Option<bool> {
        let code = self.world().module(module);
        let written = code.function(function);
        if written.waits || written.yields {
            return None;
        }
        let from = |source: &From| matches!(source, From::Parameter(of, at) if (*of, *at) == (function, index));
        let symbols = (0..code.symbols.len())
            .filter(|symbol| code.symbols[*symbol].sources.iter().any(|source| from(&source.from)));
        let mut uses = Uses {
            judge: self,
            module,
            region: written.node,
            giver: Some(function),
            is_given_back: false,
            seen: HashSet::new(),
        };
        symbols
            .collect::<Vec<_>>()
            .into_iter()
            .all(|symbol| uses.variable(symbol))
            .then_some(uses.is_given_back)
    }
}

impl Uses<'_, '_> {
    fn variable(&mut self, symbol: Symbol) -> bool {
        if !self.seen.insert(symbol) || self.judge.world().symbol_type(self.module, symbol).is_plain() {
            return true;
        }
        let code = self.judge.world().module(self.module);
        let mut uses = code.symbols[symbol]
            .uses
            .iter()
            .filter(|used| !matches!(code.kind(code.parent(**used)), Kind::Assign { target, .. } if target == *used));
        uses.all(|used| self.is_read(*used))
    }

    /// The variables that a loop, a pattern or a parameter fills from a value.
    fn variables(&mut self, wanted: impl Fn(&From) -> bool) -> bool {
        let code = self.judge.world().module(self.module);
        let filled = (0..code.symbols.len())
            .filter(|symbol| code.symbols[*symbol].sources.iter().any(|source| wanted(&source.from)));
        filled
            .collect::<Vec<_>>()
            .into_iter()
            .all(|symbol| self.variable(symbol))
    }

    fn has_plain_elements(&self, id: Id) -> bool {
        let world = self.judge.world();
        let list = world.type_of(self.module, id);
        matches!(list.written, Type::List(_) | Type::Tuple(_)) && world.element(&list).is_plain()
    }

    /// Whether the code around a value that is the answer, a part of it, or holds it only reads it.
    fn is_read(&mut self, id: Id) -> bool {
        let world = self.judge.world();
        if !world.step() {
            return false;
        }
        if world.is_plain(self.module, id) {
            return true;
        }
        let code = world.module(self.module);
        let above = code.parent(id);
        match code.kind(above) {
            Kind::Binary {
                operator: Operator::Same | Operator::Different,
                left,
                right,
            } => world.is_plain(self.module, if *left == id { *right } else { *left }),
            Kind::List(_) | Kind::Not(_) | Kind::Unary(_) | Kind::Binary { .. } | Kind::Template(_) => true,
            Kind::If { .. } | Kind::Switch { .. } => true,
            Kind::Loop { turns, .. } => match turns {
                Turns::Of { list, .. } if *list == id => {
                    self.variables(|from| matches!(from, From::Element(list) if *list == id))
                }
                _ => true,
            },
            Kind::Choice { test, .. } => *test == id || self.is_read(above),
            Kind::Logic { .. } | Kind::Array(_) | Kind::Object(_) => self.is_read(above),
            Kind::Member { name, .. } => name == "length" || name == "size" || self.member(id, above),
            Kind::Index { key, .. } => *key == id || self.member(id, above),
            Kind::Sequence(all) => all.last() != Some(&id) || self.is_read(above),
            Kind::Declare { init, .. } if *init == Some(id) => {
                self.variables(|from| matches!(from, From::Value(value) if *value == id))
            }
            Kind::Assign { target, value, .. } if *value == id => match code.kind(*target) {
                Kind::Name(symbol) => code.declares(self.region, *symbol) && self.variable(*symbol),
                _ => false,
            },
            Kind::Call { callee, given, .. } => *callee != id && self.argument(id, above, given),
            Kind::Return(_) => self.given_back(above),
            Kind::Function(function) if code.function(*function).body == id => self.given_back(id),
            _ => false,
        }
    }

    fn member(&mut self, id: Id, member: Id) -> bool {
        let code = self.judge.world().module(self.module);
        let above = code.parent(member);
        match code.kind(above) {
            Kind::Assign { target, .. } if *target == member => false,
            Kind::Targets(_) | Kind::Step(_) | Kind::Delete(_) => false,
            Kind::Call { callee, given, .. } if *callee == member => self.method(id, above, given),
            _ => self.is_read(member),
        }
    }

    /// A method of the answer.
    fn method(&mut self, id: Id, call: Id, given: &[Item]) -> bool {
        let world = self.judge.world();
        let code = world.module(self.module);
        match world.called(self.module, call) {
            Called::Method { name, .. } => {
                if changes(&name) {
                    return false;
                }
                let callback = given.first().filter(|_| runs_for_each(&name));
                if let Some(callback) = callback.filter(|_| !self.has_plain_elements(id)) {
                    let place = usize::from(name.starts_with("reduce"));
                    let read = match code.kind(callback.value) {
                        Kind::Function(function) => {
                            self.variables(|from| matches!(from, From::Parameter(of, _) if of == function))
                        }
                        Kind::Global(_) => true,
                        _ => match self.judge.flow.callback(self.module, callback.value) {
                            Some((home, function)) => self.judge.only_reads(home, function, place).is_some(),
                            None => false,
                        },
                    };
                    if !read {
                        return false;
                    }
                }
                let answers = matches!(
                    name.as_str(),
                    "has" | "includes" | "indexOf" | "some" | "every" | "findIndex" | "join" | "forEach" | "isSubsetOf"
                );
                answers || self.is_read(call)
            }
            Called::Project { module, function, .. } => {
                let effects = self.judge.flow.effects(self.module, call);
                let method = world.module(module).function(function).class.is_some();
                method && effects.is_known() && effects.writes.is_empty() && self.is_read(call)
            }
            _ => false,
        }
    }

    fn argument(&mut self, id: Id, call: Id, given: &[Item]) -> bool {
        let world = self.judge.world();
        let Some(place) = given.iter().position(|item| item.value == id) else {
            return false;
        };
        if given[place].spread && self.has_plain_elements(id) {
            return true;
        }
        match world.called(self.module, call) {
            Called::Method { name, .. } => match name.as_str() {
                name if fills(name) => false,
                "concat" | "union" | "reduce" | "reduceRight" => self.is_read(call),
                _ => true,
            },
            Called::Global { name, .. } => match name.as_str() {
                "Object.assign" => place > 0 && self.is_read(call),
                name if name.starts_with("console.") || name.starts_with("Math.") || name.starts_with("JSON.") => true,
                _ => self.is_read(call),
            },
            Called::Project { module, function, .. } => {
                if given.iter().take(place + 1).any(|item| item.spread) {
                    return false;
                }
                let own = Some((module, function, place));
                let effects = self.judge.flow.effects_of(module, function);
                if effects.is_unread || effects.writes.iter().any(|root| root.parameter() == own) {
                    return false;
                }
                match self.judge.only_reads(module, function, place) {
                    Some(given_back) => !given_back || self.is_read(call),
                    None => false,
                }
            }
            _ => false,
        }
    }

    fn given_back(&mut self, id: Id) -> bool {
        let world = self.judge.world();
        let code = world.module(self.module);
        let Some(function) = code.holder(id) else { return false };
        if self.giver == Some(function) {
            self.is_given_back = true;
            return true;
        }
        match world
            .handed_to(self.module, function)
            .map(|(call, _)| world.called(self.module, call))
        {
            Some(Called::Method { name, .. }) => TESTS.contains(&name.as_str()),
            _ => false,
        }
    }
}
