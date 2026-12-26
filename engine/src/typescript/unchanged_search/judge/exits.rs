//! Whether a loop goes on after a statement.
use super::Judge;
use super::loops::Turn;
use crate::typescript::unchanged_search::code::{Id, Kind, Literal};

/// What a statement surely leaves.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Exit {
    Nothing,
    /// A loop or callback inside the turn.
    Inner,
    Turn,
    Loop,
}

/// The value that makes a method stop at an element.
fn stops_at(method: Option<&str>) -> Option<bool> {
    match method? {
        "some" | "find" | "findIndex" | "findLast" | "findLastIndex" => Some(true),
        "every" => Some(false),
        _ => None,
    }
}

impl Judge<'_> {
    fn returned(&self, id: Id, value: Option<Id>, turn: &Turn) -> Exit {
        let holder = self
            .code
            .above(id)
            .find(|above| matches!(self.code.kind(*above), Kind::Function(_)));
        if holder == Some(turn.node) {
            let written = match value.map(|value| self.code.kind(value)) {
                Some(Kind::Literal(Literal::Flag(flag))) => Some(*flag),
                _ => None,
            };
            let stops = written.is_some() && written == stops_at(turn.method.as_deref());
            return if stops { Exit::Loop } else { Exit::Turn };
        }
        match holder {
            Some(holder) if holder != turn.node && self.code.holds(turn.node, holder) => Exit::Inner,
            _ => Exit::Loop,
        }
    }

    fn left(&self, id: Id, again: bool, label: Option<&str>, turn: &Turn) -> Exit {
        let target = self.code.above(id).find(|above| match (self.code.kind(*above), label) {
            (Kind::Labeled { label: named, .. }, Some(label)) => named == label,
            (Kind::Loop { .. }, None) => true,
            (Kind::Switch { .. }, None) => !again,
            _ => false,
        });
        let target = target.map(|target| match self.code.kind(target) {
            Kind::Labeled { body, .. } => *body,
            _ => target,
        });
        match target {
            Some(target) if target == turn.node => {
                if again {
                    Exit::Turn
                } else {
                    Exit::Loop
                }
            }
            Some(target) if self.code.holds(turn.node, target) => Exit::Inner,
            _ => Exit::Loop,
        }
    }

    pub fn exit(&self, id: Id, turn: &Turn) -> Exit {
        match self.code.kind(id) {
            Kind::Return(value) => self.returned(id, *value, turn),
            Kind::Throw(_) => Exit::Loop,
            Kind::Leave { again, label } => self.left(id, *again, label.as_deref(), turn),
            Kind::If { yes, no: Some(no), .. } => self.exit(*yes, turn).min(self.exit(*no, turn)),
            Kind::List(all) => {
                let mut exits = all.iter().map(|one| self.exit(*one, turn));
                exits.find(|exit| *exit != Exit::Nothing).unwrap_or(Exit::Nothing)
            }
            Kind::Try { body, .. } | Kind::Labeled { body, .. } => self.exit(*body, turn),
            _ => Exit::Nothing,
        }
    }

    /// Whether the loop ends once the call has run.
    pub fn ends_after(&self, call: Id, turn: &Turn) -> bool {
        let (mut at, mut reached) = (call, true);
        for above in self.code.above(call).take_while(|above| *above != turn.node) {
            if matches!(self.code.kind(above), Kind::Loop { .. } | Kind::Function(_)) {
                reached = true;
            } else if reached {
                let next = match self.code.kind(above) {
                    Kind::List(all) => {
                        let after = all.iter().skip_while(|one| **one != at).skip(1);
                        let mut exits = after.map(|one| self.exit(*one, turn));
                        exits.find(|exit| *exit != Exit::Nothing).unwrap_or(Exit::Nothing)
                    }
                    Kind::If { test, .. } if *test != at => Exit::Nothing,
                    _ => self.exit(above, turn),
                };
                if next == Exit::Loop {
                    return true;
                }
                reached = next == Exit::Nothing;
            }
            at = above;
        }
        false
    }
}
