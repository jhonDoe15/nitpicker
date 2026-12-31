//! A written path read in the scope of a node of the file's tree. The text of a macro argument has no node of its own
//! in that tree, so the node holding it (the macro's token tree) gives the scope the text is read in.
use super::{CRATE, EXTERN, Lookup, Model, Position, SELF, SUPER, holder, locals::bound_locally, segments};
use crate::rust::crates::scope::Scope;
use std::path::PathBuf;
use tree_sitter::Node;

impl<'f> Model<'f> {
    /// The canonical path the text names, read in the scope of `node`: the answer `resolve` gives for a node with that
    /// text. `None` when it names a local variable, `Self`, a method of a value, or anything the model cannot place.
    pub(in crate::rust) fn resolve_written(&self, node: Node<'f>, written: &str) -> Option<String> {
        self.resolve_written_in(node, written, &[])
    }

    /// `resolve_written` for a text inside blocks of a macro's arguments, whose scopes are given innermost first.
    pub(in crate::rust) fn resolve_written_in(
        &self,
        node: Node<'f>,
        written: &str,
        blocks: &[Scope],
    ) -> Option<String> {
        let path = segments(written)?;
        let first = path.first()?;
        if first == "Self"
            || first == "$crate"
            || (path.len() == 1 && bound_locally(self.file, &mut self.cache.locals.borrow_mut(), node, first))
        {
            return None;
        }
        self.placed(node, &path, blocks)
    }

    /// `resolve_written` for a type path, which a variable of the same name does not shadow.
    pub(in crate::rust) fn resolve_type(&self, node: Node<'f>, written: &str) -> Option<String> {
        self.resolve_type_in(node, written, &[])
    }

    /// `resolve_type` inside blocks of a macro's arguments, as `resolve_written_in` takes them.
    pub(in crate::rust) fn resolve_type_in(&self, node: Node<'f>, written: &str, blocks: &[Scope]) -> Option<String> {
        let path = segments(written)?;
        if path.first()? == "Self" || path.first()? == "$crate" {
            return None;
        }
        self.placed(node, &path, blocks)
    }

    pub(in crate::rust) fn definition(
        &self,
        node: Node<'f>,
        written: &str,
        blocks: &[Scope],
    ) -> Option<(PathBuf, String)> {
        let path = segments(written)?;
        let Lookup::Found(place) = self.looked_up(node, &path, blocks)? else {
            return None;
        };
        let (name, module) = place.path.split_last()?;
        let home = place.home?;
        let file = home.package.crates.get(home.root)?.module(module)?.file.clone();
        Some((file, name.clone()))
    }

    fn placed(&self, node: Node<'f>, path: &[String], blocks: &[Scope]) -> Option<String> {
        match self.looked_up(node, path, blocks)? {
            Lookup::Found(place) => Some(place.render()),
            _ => None,
        }
    }

    /// A path looked up in the given blocks first, then from the scope of the node.
    pub(super) fn looked_up(&self, node: Node<'f>, path: &[String], blocks: &[Scope]) -> Option<Lookup> {
        let here = Position::Lexical(holder(node)?);
        let (first, rest) = path.split_first()?;
        if ![EXTERN, CRATE, SELF, SUPER].contains(&first.as_str()) {
            for block in blocks {
                match self.in_scope_of(&here, block, first, 0) {
                    Lookup::Absent => {}
                    Lookup::Found(base) => return Some(self.walk(base, rest, 0)),
                    Lookup::Unknown => return Some(Lookup::Unknown),
                }
            }
        }
        Some(self.path_from(&here, path, 0, None))
    }
}
