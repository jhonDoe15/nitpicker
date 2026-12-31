//! What the compiler has answered already about nodes, their types or their symbols, by file and node.
use rustc_hash::FxHashMap;

pub struct Kept<T> {
    files: FxHashMap<String, FxHashMap<u32, Option<T>>>,
    count: usize,
}

impl<T> Default for Kept<T> {
    fn default() -> Kept<T> {
        Kept {
            files: FxHashMap::default(),
            count: 0,
        }
    }
}

impl<T: Clone> Kept<T> {
    /// The answer kept for a node: `None` when it was never asked, `Some(None)` when it has none.
    pub fn known(&self, path: &str, node: u32) -> Option<Option<T>> {
        self.files.get(path)?.get(&node).cloned()
    }

    /// Forgets every answer when more than `limit` are kept.
    pub fn release_over(&mut self, limit: usize) {
        if self.count > limit {
            self.files.clear();
            self.count = 0;
        }
    }

    pub fn keep(&mut self, path: &str, node: u32, found: Option<T>) {
        if !self.files.contains_key(path) {
            self.files.insert(path.to_string(), FxHashMap::default());
        }
        if let Some(nodes) = self.files.get_mut(path) {
            self.count += usize::from(nodes.insert(node, found).is_none());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_an_answer_for_the_node_it_was_asked_about() {
        let mut kept = Kept::<u8>::default();
        kept.keep("/src/a.ts", 12, None);
        assert!(kept.known("/src/a.ts", 12).is_some_and(|found| found.is_none()));
        assert!(kept.known("/src/a.ts", 13).is_none());
        assert!(kept.known("/src/b.ts", 12).is_none());
    }

    #[test]
    fn forgets_answers_only_when_there_are_too_many() {
        let mut kept = Kept::<u8>::default();
        kept.keep("/src/a.ts", 12, None);
        kept.keep("/src/b.ts", 12, None);
        kept.release_over(2);
        assert!(kept.known("/src/a.ts", 12).is_some());
        kept.release_over(1);
        assert!(kept.known("/src/a.ts", 12).is_none());
    }
}
