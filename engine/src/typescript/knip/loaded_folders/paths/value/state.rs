//! What is known so far of the names and functions of a module, so that each is read once, also when it is set from
//! itself.
use super::super::changes::Field;
use super::Texts;
use oxc_semantic::SymbolId;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;

/// How many times a value that is set from itself is read: once for what it starts as, then for what is added.
const MAX_PASSES: usize = 3;
/// How many expressions the reading of one path may take.
const MAX_READS: usize = 20_000;
const NOTHING_OPEN: usize = usize::MAX;

#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Part {
    Name(SymbolId),
    Property(SymbolId, String),
    Field(Field),
    Function(u32),
}

pub struct State {
    /// What is being read, with the values found for it so far.
    open: RefCell<Vec<(Part, Texts)>>,
    known: RefCell<HashMap<Part, Texts>>,
    /// The outermost open part that was asked for again.
    lowest: Cell<usize>,
    left: Cell<usize>,
}

impl State {
    pub fn new() -> State {
        State {
            open: RefCell::default(),
            known: RefCell::default(),
            lowest: Cell::new(NOTHING_OPEN),
            left: Cell::new(MAX_READS),
        }
    }

    pub fn restart(&self) {
        self.left.set(MAX_READS);
    }

    /// Whether one more expression may be read.
    pub fn may_read(&self) -> bool {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        left > 0
    }

    fn so_far(&self, part: &Part) -> Option<Texts> {
        if let Some(texts) = self.known.borrow().get(part) {
            return Some(texts.clone());
        }
        let open = self.open.borrow();
        let at = open.iter().position(|(each, _)| each == part)?;
        self.lowest.set(self.lowest.get().min(at));
        Some(open[at].1.clone())
    }

    /// The values of a part, read by `read`, which may ask for the same part again.
    pub fn settled(&self, part: Part, read: impl Fn() -> Texts) -> Texts {
        if let Some(texts) = self.so_far(&part) {
            return texts;
        }
        let at = self.open.borrow().len();
        self.open.borrow_mut().push((part.clone(), Texts::new()));
        let before = self.lowest.replace(NOTHING_OPEN);
        let mut found = Texts::new();
        for _ in 0..MAX_PASSES {
            found = read();
            let is_new = std::mem::replace(&mut self.open.borrow_mut()[at].1, found.clone()) != found;
            if self.lowest.get() == NOTHING_OPEN || !is_new {
                break;
            }
        }
        self.open.borrow_mut().pop();
        let lowest = self.lowest.get();
        let is_complete = lowest == NOTHING_OPEN || lowest >= at;
        if is_complete && self.left.get() > 0 {
            self.known.borrow_mut().insert(part, found.clone());
        }
        self.lowest.set(if is_complete { before } else { before.min(lowest) });
        found
    }
}
