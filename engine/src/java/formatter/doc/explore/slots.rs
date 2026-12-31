/// What was chosen for a document or tag.
#[derive(Debug)]
pub enum Slot {
    OneLine(usize, bool),
    Broken(usize, Option<usize>),
    Text(usize, Option<String>),
    Taken(usize, bool),
}

/// The choices so far. Each change is kept, so that a try can be undone and done again.
pub struct Slots {
    pub one_line: Vec<bool>,
    /// The new column of a broken break.
    pub broken: Vec<Option<usize>>,
    pub texts: Vec<Option<String>>,
    pub taken: Vec<bool>,
    changes: Vec<Slot>,
}

impl Slots {
    pub fn new(docs: usize, tags: usize) -> Self {
        Slots {
            one_line: vec![false; docs],
            broken: vec![None; docs],
            texts: vec![None; docs],
            taken: vec![false; tags],
            changes: Vec::new(),
        }
    }

    fn swap(&mut self, slot: &mut Slot) {
        match slot {
            Slot::OneLine(at, value) => std::mem::swap(&mut self.one_line[*at], value),
            Slot::Broken(at, value) => std::mem::swap(&mut self.broken[*at], value),
            Slot::Text(at, value) => std::mem::swap(&mut self.texts[*at], value),
            Slot::Taken(at, value) => std::mem::swap(&mut self.taken[*at], value),
        }
    }

    pub fn set(&mut self, mut slot: Slot) {
        self.swap(&mut slot);
        self.changes.push(slot);
    }

    pub fn mark(&self) -> usize {
        self.changes.len()
    }

    /// Takes back what was chosen since a mark.
    pub fn undo(&mut self, mark: usize) -> Vec<Slot> {
        let mut undone = self.changes.split_off(mark);
        undone.iter_mut().rev().for_each(|slot| self.swap(slot));
        undone
    }

    pub fn redo(&mut self, undone: Vec<Slot>) {
        for slot in undone {
            self.set(slot);
        }
    }
}
