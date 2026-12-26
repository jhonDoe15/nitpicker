use super::RustTree;
use crate::engine::source::SourceFile;
use std::cell::RefCell;
use std::rc::Rc;

/// The tree built last, with the parse and the text it was built from. The parse is kept so that no other one takes its
/// place in memory and is mistaken for it; another parse of the same text shares the tree too.
struct Kept {
    parsed: tree_sitter::Tree,
    text: String,
    tree: Rc<RustTree>,
}

thread_local! {
    static LAST: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

impl RustTree {
    /// The tree of a file, built once for every rule that checks it: the runner checks one file at a time on a
    /// thread, so the built-in rules and the custom ones reuse the tree the first of them built.
    pub fn shared(file: &SourceFile) -> Rc<RustTree> {
        LAST.with(|last| {
            let mut last = last.borrow_mut();
            let kept = last
                .as_ref()
                .filter(|kept| kept.parsed.shares_nodes(&file.tree) || kept.text == file.text);
            if let Some(kept) = kept {
                return kept.tree.clone();
            }
            let tree = Rc::new(RustTree::of(file));
            *last = Some(Kept {
                parsed: file.tree.clone(),
                text: file.text.clone(),
                tree: tree.clone(),
            });
            tree
        })
    }
}
