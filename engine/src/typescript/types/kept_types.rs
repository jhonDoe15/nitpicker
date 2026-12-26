//! Types of nodes the compiler has answered already, by file and node.
use super::protocol::handles::parse_handle;
use super::server::Type;
use std::collections::HashMap;

#[derive(Default)]
pub struct KeptTypes {
    files: HashMap<String, HashMap<u32, Option<Type>>>,
}

impl KeptTypes {
    /// The answer kept for a node: `None` when it was never asked, `Some(None)` when it has no type.
    pub fn known(&self, handle: &str) -> Option<Option<Type>> {
        let (index, _, path) = parse_handle(handle)?;
        self.files.get(path)?.get(&index).cloned()
    }

    /// Forgets every answer when more than `limit` are kept.
    pub fn release_over(&mut self, limit: usize) {
        if self.files.values().map(HashMap::len).sum::<usize>() > limit {
            self.files.clear();
        }
    }

    pub fn keep(&mut self, handle: &str, found: Option<Type>) {
        let Some((index, _, path)) = parse_handle(handle) else {
            return;
        };
        if !self.files.contains_key(path) {
            self.files.insert(path.to_string(), HashMap::new());
        }
        if let Some(nodes) = self.files.get_mut(path) {
            nodes.insert(index, found);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_an_answer_for_the_node_it_was_asked_about() {
        let mut kept = KeptTypes::default();
        kept.keep("12.79.#3./src/a.ts", None);
        assert!(kept.known("12.79.#3./src/a.ts").is_some_and(|found| found.is_none()));
        assert!(kept.known("13.79.#3./src/a.ts").is_none());
        assert!(kept.known("12.79.#4./src/b.ts").is_none());
    }

    #[test]
    fn forgets_answers_only_when_there_are_too_many() {
        let mut kept = KeptTypes::default();
        kept.keep("12.79.#3./src/a.ts", None);
        kept.keep("12.79.#4./src/b.ts", None);
        kept.release_over(2);
        assert!(kept.known("12.79.#3./src/a.ts").is_some());
        kept.release_over(1);
        assert!(kept.known("12.79.#3./src/a.ts").is_none());
    }
}
