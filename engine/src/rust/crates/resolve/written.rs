//! A written path read in the scope of a node of the file's tree. The text of a macro argument has no node of its own
//! in that tree, so the node holding it (the macro's token tree) gives the scope the text is read in.
use super::{Lookup, Model, Position, holder, locals::bound_locally, segments};
use std::path::PathBuf;
use tree_sitter::Node;

impl<'f> Model<'f> {
    /// The canonical path the text names, read in the scope of `node`: the answer `resolve` gives for a node with that
    /// text. `None` when it names a local variable, `Self`, a method of a value, or anything the model cannot place.
    pub(in crate::rust) fn resolve_written(&self, node: Node<'f>, written: &str) -> Option<String> {
        let path = segments(written)?;
        let first = path.first()?;
        if first == "Self" || first == "$crate" || (path.len() == 1 && bound_locally(self.file, node, first)) {
            return None;
        }
        self.placed(node, &path)
    }

    /// `resolve_written` for a type path, which a variable of the same name does not shadow.
    pub(in crate::rust) fn resolve_type(&self, node: Node<'f>, written: &str) -> Option<String> {
        let path = segments(written)?;
        if path.first()? == "Self" || path.first()? == "$crate" {
            return None;
        }
        self.placed(node, &path)
    }

    pub(in crate::rust) fn definition(&self, node: Node<'f>, written: &str) -> Option<(PathBuf, String)> {
        let path = segments(written)?;
        let Lookup::Found(place) = self.path_from(&Position::Lexical(holder(node)?), &path, 0, None) else {
            return None;
        };
        let (name, module) = place.path.split_last()?;
        let home = place.home?;
        let file = home.package.crates.get(home.root)?.module(module)?.file.clone();
        Some((file, name.clone()))
    }

    fn placed(&self, node: Node<'f>, path: &[String]) -> Option<String> {
        match self.path_from(&Position::Lexical(holder(node)?), path, 0, None) {
            Lookup::Found(place) => Some(place.render()),
            _ => None,
        }
    }
}
