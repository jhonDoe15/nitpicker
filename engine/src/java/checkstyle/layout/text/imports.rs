use std::collections::{HashMap, HashSet};

use super::super::Layout;
use crate::java::checkstyle::javadoc::JNode;
use crate::java::checkstyle::report::Report;
use crate::java::checkstyle::tree::Id;

const CHECK: &str = "imports.UnusedImportsCheck";
const TYPES: &[&str] = &["CLASS_DEF", "INTERFACE_DEF", "ENUM_DEF", "RECORD_DEF", "ANNOTATION_DEF"];

/// The scopes that declare a type with an imported name, by that name.
type Declared<'f> = HashMap<&'f str, Vec<Id>>;

impl<'f> Layout<'_, 'f> {
    /// UnusedImports: an imported name that neither the code nor a Javadoc reference uses. A type declared around
    /// the use hides the import.
    pub fn unused_imports(&self, report: &mut Report) {
        let imports: Vec<Import> = self.tree.ids().filter_map(|id| self.import(id)).collect();
        if imports.is_empty() {
            return;
        }
        let names: HashSet<&str> = imports.iter().map(|import| import.name).collect();
        let declared = self.declared(&names);
        let mut used: HashSet<&str> = HashSet::new();
        for id in self
            .tree
            .ids()
            .filter(|id| self.tree.kind(*id) == "IDENT" && self.is_reference(*id))
        {
            let name = self.tree.text(id);
            if names.contains(name) && !used.contains(name) && !self.is_hidden(id, declared.get(name)) {
                used.insert(name);
            }
        }
        let mut referenced = Vec::new();
        for (start, root) in self.docs {
            references(root, &mut |name| {
                if let Some(name) = names
                    .get(name)
                    .filter(|name| !self.is_hidden_at(*start, declared.get(**name)))
                {
                    referenced.push(*name);
                }
            });
        }
        used.extend(referenced);
        for import in imports {
            let is_always_unused = import
                .path
                .strip_prefix("java.lang.")
                .is_some_and(|rest| !rest.contains('.'));
            if is_always_unused || !used.contains(import.name) {
                self.report(import.start, CHECK, format!("Unused import - {}.", import.path), report);
            }
        }
    }

    fn import(&self, id: Id) -> Option<Import<'f>> {
        let tree = self.tree;
        if !matches!(tree.kind(id), "IMPORT" | "STATIC_IMPORT") {
            return None;
        }
        let whole = tree
            .children(id)
            .iter()
            .copied()
            .find(|child| matches!(tree.kind(*child), "DOT" | "IDENT"))?;
        let mut parts = Vec::new();
        let mut at = whole;
        while tree.kind(at) == "DOT" {
            parts.push(tree.last(at)?);
            at = tree.first(at)?;
        }
        parts.push(at);
        let name = *parts.first()?;
        if tree.kind(name) != "IDENT" {
            return None;
        }
        let path = parts
            .iter()
            .rev()
            .map(|part| tree.text(*part))
            .collect::<Vec<_>>()
            .join(".");
        Some(Import {
            name: tree.text(name),
            path,
            start: tree.token(at).start,
        })
    }

    fn declared(&self, names: &HashSet<&str>) -> Declared<'f> {
        let mut declared = Declared::new();
        for id in self.tree.ids().filter(|id| TYPES.contains(&self.tree.kind(*id))) {
            let name = self.tree.child(id, "IDENT").map_or("", |name| self.tree.text(name));
            if let Some(scope) = self.tree.parent(id).filter(|_| names.contains(name)) {
                declared.entry(name).or_default().push(scope);
            }
        }
        declared
    }

    /// Whether an identifier may name an import: not the member that ends a dotted name or follows another member,
    /// and not the name a method or type declares.
    fn is_reference(&self, id: Id) -> bool {
        match self.tree.parent_kind(id) {
            "DOT" | "METHOD_REF" => {
                self.tree.next(id).is_some()
                    && self
                        .tree
                        .previous(id)
                        .is_none_or(|before| self.tree.kind(before) != "DOT")
            }
            "METHOD_DEF" | "IMPORT" | "STATIC_IMPORT" => false,
            kind => !TYPES.contains(&kind),
        }
    }

    fn is_hidden(&self, id: Id, scopes: Option<&Vec<Id>>) -> bool {
        let is_scope = |above: Id| scopes.is_some_and(|scopes| scopes.contains(&above));
        std::iter::successors(self.tree.parent(id), |above| self.tree.parent(*above)).any(is_scope)
    }

    /// The same for a comment, which the tree does not hold.
    fn is_hidden_at(&self, at: usize, scopes: Option<&Vec<Id>>) -> bool {
        scopes.into_iter().flatten().any(|scope| {
            let end = self.tree.last(*scope).map_or(0, |last| self.tree.token(last).end);
            self.tree.parent(*scope).is_none() || (self.tree.token(*scope).start..end).contains(&at)
        })
    }
}

struct Import<'f> {
    name: &'f str,
    path: String,
    start: usize,
}

/// The names a Javadoc comment refers to. The text of `{@index}` and `{@systemProperty}` holds no references.
fn references<'n>(node: &'n JNode, found: &mut impl FnMut(&'n str)) {
    let first = |name: &'n str| name.split('.').next().unwrap_or(name);
    let name = |kind| node.first(kind).map(|name| name.text.as_str());
    match node.kind {
        "REFERENCE" => name("IDENTIFIER").map(first).into_iter().for_each(&mut *found),
        "THROWS_BLOCK_TAG" | "EXCEPTION_BLOCK_TAG" => name("IDENTIFIER").into_iter().for_each(&mut *found),
        "PARAMETER_TYPE" => {
            let name = first(&node.text);
            found(name.strip_suffix("[]").unwrap_or(name));
        }
        "CUSTOM_INLINE_TAG" if matches!(name("TAG_NAME"), Some("index" | "systemProperty")) => return,
        _ => {}
    }
    for child in &node.children {
        references(child, found);
    }
}
