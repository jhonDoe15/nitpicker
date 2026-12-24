//! Which module files a file reaches: one import per `use` and per path written from `crate`, `self`, `super`, a
//! child module, an imported name or a workspace crate, to the file of the deepest module the path walks through.
//! Re-exports are not followed, so an import through a module stays an import of that module. Test code is left out,
//! and a path the module tree cannot place gives nothing.
use super::{CRATE, EXTERN, FIRST_EDITION, GLOB_IMPORT, Home, Lookup, Model, Position, SELF, SUPER, holder, segments};
use crate::engine::source::{named_children, parent};
use crate::rust::crates::DEPTH;
use crate::rust::crates::scope;
use crate::rust::structure::inner_test;
use std::collections::BTreeSet;
use std::path::PathBuf;
use tree_sitter::Node;

const GLOB: &str = "*";
const PUBLIC: &[&str] = &["pub", "pub(crate)"];
const PATHS: &[&str] = &["scoped_identifier", "scoped_type_identifier"];

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Import {
    pub to: PathBuf,
    /// The name the path ends in, `*` for a glob.
    pub name: String,
    /// Whether a `use` with a visibility passes the name on.
    pub reexport: bool,
}

impl<'f> Model<'f> {
    pub fn imports(&self) -> Vec<Import> {
        let mut found = BTreeSet::new();
        let mut pending = vec![self.file.tree.root_node()];
        while let Some(node) = pending.pop() {
            let holds_items = matches!(node.kind(), "source_file" | "declaration_list");
            if crate::rust::is_test(&crate::rust::attributes(self.file, node)) || holds_items && inner_test(self.file, node) {
                continue;
            }
            match node.kind() {
                "use_declaration" => self.used(node, &mut found),
                "visibility_modifier" | "attribute_item" | "inner_attribute_item" => {}
                kind => {
                    if PATHS.contains(&kind) && !parent(node).is_some_and(|outer| PATHS.contains(&outer.kind())) {
                        self.written_path(node, &mut found);
                    }
                    pending.extend(named_children(node));
                }
            }
        }
        found.into_iter().collect()
    }

    fn used(&self, declaration: Node<'f>, found: &mut BTreeSet<Import>) {
        let reexport = named_children(declaration)
            .iter()
            .any(|child| child.kind() == "visibility_modifier" && PUBLIC.contains(&self.file.text_of(*child)));
        for used in scope::used(self.file.text_of(declaration)) {
            let Some((to, whole)) = self.module_file(declaration, &used.path, true) else { continue };
            let name = if used.glob && whole { GLOB.to_string() } else { used.path.last().cloned().unwrap_or_default() };
            found.insert(Import { to, name, reexport });
        }
    }

    fn written_path(&self, node: Node<'f>, found: &mut BTreeSet<Import>) {
        let Some(path) = segments(self.file.text_of(node)) else { return };
        let Some((to, _)) = self.module_file(node, &path, false) else { return };
        let name = path.last().cloned().unwrap_or_default();
        found.insert(Import { to, name, reexport: false });
    }

    /// The file of the deepest module a path walks through, when the module tree places all of it, and whether the
    /// whole path names modules.
    fn module_file(&self, node: Node<'f>, path: &[String], in_use: bool) -> Option<(PathBuf, bool)> {
        let here = Position::Lexical(holder(node)?);
        let (home, mut module, rest) = self.start(&here, path, in_use, 0)?;
        let tree = home.package.crates.get(home.root)?;
        let mut whole = true;
        while !module.is_empty() && tree.module(&module).is_none() {
            module.pop();
            whole = false;
        }
        for segment in rest {
            module.push(segment.clone());
            if tree.module(&module).is_some() {
                continue;
            }
            module.pop();
            whole = false;
            let holds = tree.module(&module).is_some_and(|outer| {
                let scope = &outer.scope;
                scope.items.contains(&segment) || scope.imports.contains_key(&segment) || !scope.globs.is_empty() || scope.open
            });
            if !holds {
                return None;
            }
            break;
        }
        tree.module(&module).map(|reached| (reached.file.clone(), whole))
    }

    /// Where the first segments of a path lead, as written: a crate of the workspace, a module path in it, and the
    /// segments still to walk.
    fn start(&self, here: &Position<'f>, path: &[String], in_use: bool, depth: usize) -> Option<(Home, Vec<String>, Vec<String>)> {
        let first = path.first()?.as_str();
        let at = |count: usize, found: Lookup| match found {
            Lookup::Found(place) => Some((place.home?, place.path, path[count..].to_vec())),
            _ => None,
        };
        if matches!(first, CRATE | SELF | SUPER) {
            let count = 1 + path[1..].iter().take_while(|segment| *segment == SUPER).count();
            return at(count, self.path_from(here, &path[..count], 0, in_use.then_some(GLOB_IMPORT)));
        }
        if first == EXTERN {
            return at(2.min(path.len()), Lookup::Found(self.external(here, path.get(1)?)));
        }
        let mut position = Some(here.clone());
        while let Some(inner) = position {
            let known = self.scope_at(&inner)?;
            if known.items.contains(first) {
                let (home, module) = self.module_path(&inner)?;
                return Some((home, module, path.to_vec()));
            }
            if let Some(imported) = known.imports.get(first).filter(|imported| imported.as_slice() != [first]) {
                let longer: Vec<String> = imported.iter().chain(&path[1..]).cloned().collect();
                return (depth < DEPTH).then(|| self.start(&inner, &longer, true, depth + 1)).flatten();
            }
            position = self.outer(&inner);
        }
        if in_use && self.edition_at(here) == FIRST_EDITION {
            let (home, _) = self.module_path(here)?;
            return Some((home, Vec::new(), path.to_vec()));
        }
        at(1, Lookup::Found(self.external(here, first)))
    }
}
