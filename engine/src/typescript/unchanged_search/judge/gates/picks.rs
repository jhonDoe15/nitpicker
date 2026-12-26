//! Tests that let only one element of a list through, or a few.
use crate::typescript::unchanged_search::code::{From, Id, Joint, Kind, Literal, Operator, Part};
use crate::typescript::unchanged_search::judge::Judge;
use crate::typescript::unchanged_search::judge::loops::Turn;
use crate::typescript::unchanged_search::world::calls::Called;
use std::collections::{HashMap, HashSet};

/// Answers for a test and an outcome. A test that is made from itself counts as one that lets few turns through.
type Pinned = HashMap<(Id, bool), bool>;

/// Members that many elements have in common.
const SHARED: [&str; 18] = [
    "kind",
    "type",
    "status",
    "state",
    "role",
    "category",
    "length",
    "size",
    "parentId",
    "parent",
    "parent_id",
    "groupId",
    "ownerId",
    "categoryId",
    "folderId",
    "nodeType",
    "depth",
    "level",
];

impl Judge<'_> {
    fn is_shared(&self, id: Id, turn: &Turn) -> bool {
        let (mut at, mut seen) = (id, HashSet::new());
        while seen.insert(at) {
            let symbol = match self.code.kind(at) {
                Kind::Member { name, .. } => return SHARED.contains(&name.as_str()),
                Kind::Unary(_) | Kind::Not(_) => return true,
                Kind::Name(symbol) => *symbol,
                _ => return false,
            };
            let taken = self.code.symbols[symbol]
                .sources
                .iter()
                .any(|source| matches!(source.path.last(), Some(Part::Named(name)) if SHARED.contains(&name.as_str())));
            if taken {
                return true;
            }
            let Some(value) = self.meant(at, turn) else {
                return false;
            };
            at = value;
        }
        false
    }

    /// One side is the element or a member of it, and the other one stays the same.
    pub(super) fn picks_one(&self, left: Id, right: Id, turn: &Turn) -> bool {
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
    pub(super) fn pins(&self, test: Id, outcome: bool, turn: &Turn) -> bool {
        self.pinned(test, outcome, turn, &mut Pinned::new())
    }

    fn pinned(&self, test: Id, outcome: bool, turn: &Turn, known: &mut Pinned) -> bool {
        if let Some(known) = known.get(&(test, outcome)) {
            return *known;
        }
        known.insert((test, outcome), true);
        let found = match self.meant(test, turn) {
            Some(value) => self.pinned(value, outcome, turn, known),
            None => self.pins_itself(test, outcome, turn, known),
        };
        known.insert((test, outcome), found);
        found
    }

    fn pins_itself(&self, test: Id, outcome: bool, turn: &Turn, known: &mut Pinned) -> bool {
        match self.code.kind(test) {
            Kind::Name(_) => !outcome && self.is_position(test, turn),
            Kind::Not(inner) => self.pinned(*inner, !outcome, turn, known),
            Kind::Logic { joint, left, right } => {
                let (left, right) = (
                    self.pinned(*left, outcome, turn, known),
                    self.pinned(*right, outcome, turn, known),
                );
                if (*joint == Joint::And) == outcome {
                    left || right
                } else {
                    left && right
                }
            }
            Kind::Binary { operator, left, right } => match operator {
                Operator::Same if outcome => self.picks_one(*left, *right, turn),
                Operator::Different if !outcome => self.picks_one(*left, *right, turn),
                Operator::Less | Operator::More => {
                    let (small, large) = if (*operator == Operator::Less) == outcome {
                        (*left, *right)
                    } else {
                        (*right, *left)
                    };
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
                (Called::Global { name, .. }, Some(first)) if name == "Boolean" => {
                    self.pinned(first.value, outcome, turn, known)
                }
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
        let Kind::Name(symbol) = self.code.kind(id) else {
            return false;
        };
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
}
