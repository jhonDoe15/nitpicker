//! `analysis/imported/source-modules.mts`: the declaration a name stands for, followed through imports and
//! re-exports into other files of the project.
pub mod arrays;
pub mod types;

use super::scope::{Def, DefKind, Scopes};
use super::view::{Node, View};
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::rules::security_values::defs;
use crate::typescript::rules::signatures::name_of;
use oxc_semantic::SemanticBuilder;
use std::path::Path;

const MAX_HOPS: usize = 8;

/// A file a declaration is looked up in. The ESLint rules read an imported file without parent links, so nothing
/// that starts from a name inside a pattern is followed there.
#[derive(Clone, Copy)]
pub struct Module<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub path: &'c Path,
    pub imported: bool,
}

pub enum Declared<'d, 'c, 'a, 's> {
    Here(Module<'c, 'a, 's>, &'d Def<'s>),
    Library(&'d str),
    Unknown,
}

/// What is done with a declaration while the file that holds it is parsed.
pub type Reader<'r> = &'r mut dyn FnMut(Declared);

struct Import {
    specifier: String,
    name: String,
}

fn module_name(node: Option<Node>) -> Option<String> {
    let node = node?;
    if node.is("Literal") { node.text("value").map(|text| text.into_owned()) } else { name_of(Some(node)) }
}

fn import_of(definition: &Def) -> Option<Import> {
    let specifier = Some(definition.node).filter(|node| node.is("ImportSpecifier"))?;
    let declaration = specifier.parent().filter(|parent| parent.is("ImportDeclaration"))?;
    Some(Import { specifier: module_name(declaration.node("source"))?, name: module_name(specifier.node("imported"))? })
}

/// The definition, or the import to follow from this file.
fn settled(module: Module, found: &[Def], read: Reader) -> Option<Import> {
    let [definition] = found else {
        read(Declared::Unknown);
        return None;
    };
    if definition.kind != DefKind::ImportBinding {
        read(Declared::Here(module, definition));
        return None;
    }
    let import = import_of(definition);
    if import.is_none() {
        read(Declared::Unknown);
    }
    import
}

fn exported(module: Module, view: &View, name: &str, read: Reader) -> Option<Import> {
    let statements = view.program().nodes("body").into_iter().filter(|statement| statement.is("ExportNamedDeclaration"));
    let mut specifiers = statements.flat_map(|statement| statement.nodes("specifiers"));
    let found = specifiers.find(|specifier| module_name(specifier.node("exported")).as_deref() == Some(name));
    let local = found.and_then(|specifier| module_name(specifier.node("local"))).unwrap_or_else(|| name.to_string());
    let source = found.and_then(|specifier| specifier.parent()).and_then(|statement| module_name(statement.node("source")));
    if let Some(specifier) = source {
        return Some(Import { specifier, name: local });
    }
    let symbol = module.scopes.variable_by_name(&local, u32::MAX);
    settled(module, &symbol.map(|symbol| module.scopes.defs(symbol)).unwrap_or_default(), read)
}

/// `followed`: one import, read in the file it names, which gives the next one to follow when it re-exports.
fn followed(import: &Import, from: &mut std::path::PathBuf, read: Reader) -> Option<Import> {
    let modules = Modules::shared();
    let Some(file) = modules.followed(&import.specifier, from) else {
        let library = modules.names_library(&import.specifier, from);
        read(if library { Declared::Library(&import.specifier) } else { Declared::Unknown });
        return None;
    };
    let Ok(text) = std::fs::read(&file).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()) else {
        read(Declared::Unknown);
        return None;
    };
    let next = with_side_parsed(&file.to_string_lossy(), &text, |parsed| {
        let semantic = SemanticBuilder::new().with_build_nodes(true).build(parsed.program).semantic;
        let view = View::of(parsed.program, parsed.halves);
        let scopes = Scopes::of(&semantic, &view);
        exported(Module { scopes: &scopes, path: &file, imported: true }, &view, &import.name, read)
    });
    if next.is_none() {
        note_unread(&file);
    }
    *from = file;
    next.flatten()
}

/// `declarationOf`: reads what the identifier stands for exactly once.
pub fn declaration_of(module: Module, identifier: Node, read: Reader) {
    let mut wanted = settled(module, &defs(module.scopes, identifier), read);
    let mut from = module.path.to_path_buf();
    for _ in 0..MAX_HOPS {
        let Some(import) = wanted else { return };
        wanted = followed(&import, &mut from, read);
    }
    if wanted.is_some() {
        read(Declared::Unknown);
    }
}

/// `constantValue`: what a `const` name is set to.
pub fn constant_value<'s>(definition: &Def<'s>) -> Option<Node<'s>> {
    let constant = definition.node.parent().and_then(|list| list.text("kind")).as_deref() == Some("const");
    let named = definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    definition.node.node("init").filter(|_| definition.kind == DefKind::Variable && constant && named)
}
