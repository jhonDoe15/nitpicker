//! `written/ways.mts`: a question about a list, asked of every value or type the list may come from.
use crate::typescript::rules::support::declared::Module;
use crate::typescript::rules::support::view::Node;
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;

/// Any item of a list, or any value of an object.
pub const ANY_MEMBER: &str = "*";
const MAX_WAYS: usize = 200;
const MAX_MEMBERS: usize = 6;

/// A node, and the members read from it.
pub struct At<'v> {
    pub node: Node<'v>,
    pub path: Vec<String>,
}

/// `None` when the answer is no, else the places that must all say yes.
pub type Next<'v> = Option<Vec<At<'v>>>;

/// The places one question has read. Those in an imported file are read while that file is parsed, so the question goes
/// one level deeper there and shares them.
#[derive(Default)]
pub struct Asked(RefCell<HashSet<(PathBuf, u32, String)>>);

impl Asked {
    /// Whether the place is new, or `None` when the question has read enough.
    fn visit(&self, module: Module, at: &At) -> Option<bool> {
        let mut seen = self.0.borrow_mut();
        let new = seen.insert((module.path.to_path_buf(), at.node.index, at.path.join(".")));
        (!new || seen.len() <= MAX_WAYS && at.path.len() <= MAX_MEMBERS).then_some(new)
    }
}

/// `everyWay`.
pub fn every_way<'v>(start: At<'v>, search: Search<'_, '_, 'v, '_>, step: &dyn Fn(&At<'v>) -> Next<'v>) -> bool {
    let mut ways = vec![start];
    while let Some(at) = ways.pop() {
        match search.asked.visit(search.module, &at) {
            None => return false,
            Some(false) => {}
            Some(true) => match step(&at) {
                None => return false,
                Some(next) => ways.extend(next),
            },
        }
    }
    true
}

/// What a step needs besides the node.
#[derive(Clone, Copy)]
pub struct Search<'c, 'a, 'v, 'b> {
    pub module: Module<'c, 'a, 'v>,
    pub asked: &'b Asked,
}
