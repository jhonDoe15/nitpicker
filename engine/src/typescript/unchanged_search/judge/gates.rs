//! What has to hold for a call to run, and whether that lets many turns of the loop through.
use super::Judge;
use super::exits::Exit;
use super::loops::Turn;
use crate::typescript::unchanged_search::code::{From, How, Id, Joint, Kind, Literal, Operator, Part, Symbol};
use crate::typescript::unchanged_search::world::calls::Called;
use std::collections::HashSet;

/// Members that many elements have in common.
const SHARED: [&str; 18] = [
    "kind", "type", "status", "state", "role", "category", "length", "size", "parentId", "parent", "parent_id",
    "groupId", "ownerId", "categoryId", "folderId", "nodeType", "depth", "level",
];

/// A test on the way to a call, the outcome that lets the call run, and the code that it decides about.
struct Gate {
    test: Id,
    outcome: bool,
    scope: Id,
}

impl Judge<'_> {
    /// The value that a constant of the loop stands for.
    fn meant(&self, id: Id, turn: &Turn) -> Option<Id> {
        let Kind::Name(symbol) = self.code.kind(id) else { return None };
        let named = &self.code.symbols[*symbol];
        match named.sources.as_slice() {
            [only] if only.path.is_empty() && named.assigned.is_empty() && self.code.declares(turn.node, *symbol) => {
                match only.from {
                    From::Value(value) => Some(value),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Whether a value differs between the turns of the loop. The elements of a list that an inner loop goes through
    /// again on every turn do not.
    pub fn varies(&self, id: Id, turn: &Turn) -> bool {
        self.differs(id, turn, &mut HashSet::new())
    }

    fn differs(&self, id: Id, turn: &Turn, seen: &mut HashSet<Symbol>) -> bool {
        self.code.within(id).into_iter().any(|at| match self.code.kind(at) {
            Kind::Name(symbol) if !self.code.declares(id, *symbol) => self.symbol_differs(*symbol, turn, seen),
            _ => false,
        })
    }

    fn symbol_differs(&self, symbol: Symbol, turn: &Turn, seen: &mut HashSet<Symbol>) -> bool {
        if !seen.insert(symbol) {
            return false;
        }
        let named = &self.code.symbols[symbol];
        if named.assigned.iter().any(|by| self.code.holds(turn.node, *by)) {
            return true;
        }
        self.code.declares(turn.node, symbol)
            && named.sources.iter().any(|source| match source.from {
                From::Value(value) => self.differs(value, turn, seen),
                From::Element(list) | From::Key(list) => turn.list == Some(list) || self.differs(list, turn, seen),
                From::Parameter(function, _) => {
                    let inner = self.world().handed_to(0, function).map(|(call, _)| self.world().called(0, call));
                    match inner {
                        Some(Called::Method { object, .. }) => {
                            turn.list == Some(object) || self.differs(object, turn, seen)
                        }
                        _ => true,
                    }
                }
                From::Unknown => true,
            })
    }

    fn is_shared(&self, id: Id, turn: &Turn) -> bool {
        match self.code.kind(id) {
            Kind::Member { name, .. } => SHARED.contains(&name.as_str()),
            Kind::Unary(_) | Kind::Not(_) => true,
            Kind::Name(symbol) => {
                let taken = self.code.symbols[*symbol].sources.iter().any(|source| {
                    matches!(source.path.last(), Some(Part::Named(name)) if SHARED.contains(&name.as_str()))
                });
                taken || self.meant(id, turn).is_some_and(|value| self.is_shared(value, turn))
            }
            _ => false,
        }
    }

    /// One side is the element or a member of it, and the other one stays the same.
    fn picks_one(&self, left: Id, right: Id, turn: &Turn) -> bool {
        let says_little = |id: Id| matches!(self.code.kind(id), Kind::Literal(Literal::Flag(_) | Literal::Null));
        if says_little(left) || says_little(right) {
            return false;
        }
        match (self.varies(left, turn), self.varies(right, turn)) {
            (true, false) => !self.is_shared(left, turn),
            (false, true) => !self.is_shared(right, turn),
            _ => false,
        }
    }

    /// Whether a test has this outcome for one element or a few only.
    fn pins(&self, test: Id, outcome: bool, turn: &Turn) -> bool {
        if let Some(value) = self.meant(test, turn) {
            return self.pins(value, outcome, turn);
        }
        match self.code.kind(test) {
            Kind::Name(_) => !outcome && self.is_position(test, turn),
            Kind::Not(inner) => self.pins(*inner, !outcome, turn),
            Kind::Logic { joint, left, right } => {
                let (left, right) = (self.pins(*left, outcome, turn), self.pins(*right, outcome, turn));
                if (*joint == Joint::And) == outcome { left || right } else { left && right }
            }
            Kind::Binary { operator, left, right } => match operator {
                Operator::Same if outcome => self.picks_one(*left, *right, turn),
                Operator::Different if !outcome => self.picks_one(*left, *right, turn),
                Operator::Less | Operator::More => {
                    let (small, large) =
                        if (*operator == Operator::Less) == outcome { (*left, *right) } else { (*right, *left) };
                    self.is_position(small, turn) && self.world().is_small_number(0, large)
                }
                _ => false,
            },
            Kind::Call { given, .. } if outcome => match (self.world().called(0, test), given.first()) {
                (Called::Method { object, name }, Some(first)) => {
                    matches!(name.as_str(), "includes" | "has")
                        && self.varies(first.value, turn)
                        && !self.is_shared(first.value, turn)
                        && self.world().is_few(0, object)
                }
                (Called::Global { name, .. }, Some(first)) if name == "Boolean" => self.pins(first.value, outcome, turn),
                (Called::Global { name, .. }, Some(first)) if name == "Object.is" && given.len() == 2 => {
                    self.picks_one(first.value, given[1].value, turn)
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// The place of the element in the list.
    fn is_position(&self, id: Id, turn: &Turn) -> bool {
        let Kind::Name(symbol) = self.code.kind(id) else { return false };
        let named = &self.code.symbols[*symbol];
        named.sources.iter().any(|source| match source.from {
            From::Parameter(function, 1) => self.code.function(function).node == turn.node,
            From::Value(start) => {
                self.code.declares(turn.node, *symbol)
                    && matches!(self.code.kind(start), Kind::Literal(Literal::Number(_)))
                    && !named.assigned.is_empty()
            }
            _ => false,
        })
    }

    /// The test asks for something that the code behind it sets, so only the first turn passes.
    fn remembers(&self, gate: &Gate, turn: &Turn) -> bool {
        let mut left = vec![gate.test];
        let mut seen = HashSet::new();
        while let Some(region) = left.pop() {
            for id in self.code.within(region) {
                let Kind::Name(symbol) = self.code.kind(id) else { continue };
                if !seen.insert(*symbol) {
                    continue;
                }
                if self.code.declares(turn.node, *symbol) {
                    left.extend(self.meant(id, turn));
                    continue;
                }
                let named = &self.code.symbols[*symbol];
                if named.assigned.iter().any(|by| self.code.holds(gate.scope, *by)) || self.asks_same(id, turn) {
                    return true;
                }
            }
        }
        false
    }

    /// A list, map or object that the loop fills is asked for the same thing on every turn.
    fn asks_same(&self, used: Id, turn: &Turn) -> bool {
        let Kind::Name(symbol) = self.code.kind(used) else { return false };
        let filled = self.code.symbols[*symbol].uses.iter().any(|other| {
            self.code.holds(turn.node, *other) && self.flow.fills_at(0, *other)
        });
        if !filled {
            return false;
        }
        let above = self.code.parent(used);
        match self.code.kind(above) {
            Kind::Index { object, key } => *object == used && !self.varies(*key, turn),
            Kind::Member { name, .. } => match self.code.kind(self.code.parent(above)) {
                Kind::Call { given, .. } => given.iter().all(|item| !self.varies(item.value, turn)),
                _ => name == "length" || name == "size" || !name.is_empty(),
            },
            _ => false,
        }
    }

    /// The tests on the way to a call, or nothing when it runs in a place that says it runs once.
    fn gates(&self, call: Id, turn: &Turn) -> Option<Vec<Gate>> {
        let (mut found, mut at) = (Vec::new(), call);
        let gate = |test: Id, outcome: bool, scope: Id| Gate { test, outcome, scope };
        for above in self.code.above(call).take_while(|above| *above != turn.node) {
            match self.code.kind(above) {
                Kind::If { test, yes, .. } | Kind::Choice { test, yes, .. } if *test != at => {
                    found.push(gate(*test, *yes == at, above));
                }
                Kind::Logic { joint, left, right } if *right == at => {
                    found.push(gate(*left, *joint == Joint::And, above));
                }
                Kind::Switch { on, cases } => {
                    if let Some((Some(test), _)) = cases.iter().find(|(_, body)| *body == at) {
                        if self.picks_one(*on, *test, turn) {
                            return None;
                        }
                        found.push(gate(*on, true, above));
                    }
                }
                Kind::Assign { target, value, how: How::Keep(_) } if *value == at => {
                    let inside = self.code.base(*target).is_some_and(|symbol| self.code.declares(turn.node, symbol));
                    if !inside {
                        return None;
                    }
                }
                Kind::Throw(_) => return None,
                Kind::Try { catch, .. } if *catch == Some(at) => return None,
                Kind::List(all) => {
                    for one in all.iter().take_while(|one| **one != at) {
                        let Kind::If { test, yes, no } = self.code.kind(*one) else { continue };
                        if self.exit(*yes, turn) != Exit::Nothing {
                            found.push(gate(*test, false, above));
                        } else if no.is_some_and(|no| self.exit(no, turn) != Exit::Nothing) {
                            found.push(gate(*test, true, above));
                        }
                    }
                }
                _ => {}
            }
            at = above;
        }
        Some(found)
    }

    /// A filter before the loop lets one element through.
    fn list_is_pinned(&self, turn: &Turn) -> bool {
        let mut at = turn.list;
        while let Some(list) = at {
            at = match self.code.kind(list) {
                Kind::Name(symbol) => match self.code.symbols[*symbol].sources.as_slice() {
                    [only] if only.path.is_empty() => match only.from {
                        From::Value(value) => Some(value).filter(|value| *value != list),
                        _ => None,
                    },
                    _ => None,
                },
                Kind::Call { callee, given, .. } => {
                    let Kind::Member { object, name } = self.code.kind(*callee) else { return false };
                    let callback = given.first().map(|first| first.value).filter(|_| name == "filter");
                    if let Some(Kind::Function(function)) = callback.map(|callback| self.code.kind(callback)) {
                        let node = self.code.function(*function).node;
                        let (list, method) = (Some(*object), Some(name.clone()));
                        let inner = Turn { node, parts: vec![node], list, named: None, method };
                        let answers = self.code.answers(*function);
                        if answers.len() == 1 && self.pins(answers[0], true, &inner) {
                            return true;
                        }
                    }
                    Some(*object)
                }
                _ => None,
            };
        }
        false
    }

    pub fn runs_often(&self, call: Id, turn: &Turn) -> bool {
        let Some(gates) = self.gates(call, turn) else { return false };
        !self.ends_after(call, turn)
            && !self.list_is_pinned(turn)
            && !gates.iter().any(|gate| self.pins(gate.test, gate.outcome, turn) || self.remembers(gate, turn))
    }
}
