//! `analysis/imported/source-modules.mts`: the declaration a name stands for, followed through imports and
//! re-exports into other files of the project.
mod answers;
pub mod arrays;
pub mod closed;
mod exports;
mod members;
pub mod types;

pub use answers::Answers;
use exports::{NamedExport, default_export, exporter, named_export, passes_on, star_source};

use super::scope::{Def, DefKind, Scopes};
use super::view::{Node, View};
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::rules::security_values::{defs, is_function_node};
use crate::typescript::rules::signatures::name_of;
use oxc_semantic::SemanticBuilder;
use std::path::{Path, PathBuf};

const MAX_HOPS: usize = 8;
const DEFAULT: &str = "default";

/// A file a declaration is looked up in.
#[derive(Clone, Copy)]
pub struct Module<'c, 'a, 's> {
    pub scopes: &'c Scopes<'a, 's>,
    pub path: &'c Path,
    pub imported: bool,
}

impl<'a, 's> std::ops::Deref for Module<'_, 'a, 's> {
    type Target = Scopes<'a, 's>;

    fn deref(&self) -> &Scopes<'a, 's> {
        self.scopes
    }
}

pub enum Declared<'d, 'c, 'a, 's> {
    Here(Module<'c, 'a, 's>, &'d Def<'s>),
    /// The expression, or the function without a name, that a file exports as its default.
    Default(Module<'c, 'a, 's>, Node<'s>),
    Library(&'d str),
    Unknown,
}

/// What is done with a declaration while the file that holds it is parsed.
pub type Reader<'r> = &'r mut dyn FnMut(Declared);

/// Which meaning of a name is asked for: `const Plan` and `type Plan` can stand side by side.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Side {
    Type,
    Value,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Import {
    specifier: String,
    name: String,
    side: Side,
}

/// What is read next: an import of this file, or a name that a file has from one of its `export *`.
enum Hop {
    Import(Import),
    PassedOn(String, Side),
}

fn module_name(node: Option<Node>) -> Option<String> {
    let node = node?;
    if node.is("Literal") {
        node.text("value").map(|text| text.into_owned())
    } else {
        name_of(Some(node))
    }
}

fn import_source(definition: &Def) -> Option<String> {
    let declaration = definition
        .node
        .parent()
        .filter(|parent| parent.is("ImportDeclaration"))?;
    module_name(declaration.node("source"))
}

fn side_of(name: Node) -> Side {
    let typed = name
        .parent()
        .is_some_and(|parent| parent.is("TSTypeReference") || parent.is("TSInterfaceHeritage"));
    if typed { Side::Type } else { Side::Value }
}

/// `definitionOn`: the only definition, or the only one with the wanted meaning.
fn definition_on<'d, 's>(found: &'d [Def<'s>], side: Side) -> Option<&'d Def<'s>> {
    if let [definition] = found {
        return Some(definition);
    }
    let mut wanted = found
        .iter()
        .filter(|definition| (definition.kind == DefKind::Type) == (side == Side::Type));
    wanted.next().filter(|_| wanted.next().is_none())
}

fn import_of(definition: &Def, side: Side) -> Option<Import> {
    let name = match definition.node.kind() {
        "ImportDefaultSpecifier" => DEFAULT.to_string(),
        "ImportSpecifier" => module_name(definition.node.node("imported"))?,
        _ => return None,
    };
    Some(Import {
        specifier: import_source(definition)?,
        name,
        side,
    })
}

/// `namespaceImport`: the import that `all.name` stands for after `import * as all`.
fn namespace_import(module: Module, node: Node) -> Option<Import> {
    let (owner, name) = match node.kind() {
        "TSQualifiedName" => (node.node("left")?, node.node("right")?),
        "MemberExpression" if !node.flag("computed") => (node.node("object")?, node.node("property")?),
        _ => return None,
    };
    let found = defs(module.scopes, Some(owner).filter(|owner| owner.is("Identifier"))?);
    let [definition] = found.as_slice() else { return None };
    let all = Some(definition).filter(|definition| definition.node.is("ImportNamespaceSpecifier"))?;
    Some(Import {
        specifier: import_source(all)?,
        name: name_of(Some(name).filter(|name| name.is("Identifier")))?,
        side: side_of(node),
    })
}

/// The import a name or a member of a namespace stands for in this file.
fn wanted_import(module: Module, node: Node) -> Option<Import> {
    namespace_import(module, node).or_else(|| {
        let found = defs(module.scopes, Some(node).filter(|node| node.is("Identifier"))?);
        let [definition] = found.as_slice() else { return None };
        import_of(definition, side_of(node)).filter(|_| definition.kind == DefKind::ImportBinding)
    })
}

/// The project file that exports an imported name, and what it is called there.
pub fn imported_from(module: Module, node: Node) -> Option<(PathBuf, String)> {
    let Import { specifier, name, .. } = wanted_import(module, node)?;
    let file = Modules::shared().followed(&specifier, module.path)?;
    Some((exporter(&file, &name).unwrap_or(file), name))
}

/// The constants that a file declares with `export const`, each with its value.
pub fn exported_constants(file: &Path, read: &mut dyn FnMut(Module, String, Node)) {
    read_module(file, |module, view| {
        let exported = view
            .program()
            .nodes("body")
            .into_iter()
            .filter(|statement| statement.is("ExportNamedDeclaration"));
        let lists = exported
            .filter_map(|statement| statement.node("declaration"))
            .filter(|list| list.text("kind").as_deref() == Some("const"));
        for declarator in lists.flat_map(|list| list.nodes("declarations")) {
            let name = declarator
                .node("id")
                .filter(|id| id.is("Identifier") && id.node("typeAnnotation").is_none());
            if let Some((name, value)) = name.and_then(|id| name_of(Some(id))).zip(declarator.node("init")) {
                read(module, name, value);
            }
        }
    });
}

/// The definition, or the import to follow from this file.
fn settled(module: Module, (found, side): (&[Def], Side), read: Reader) -> Option<Hop> {
    let Some(definition) = definition_on(found, side) else {
        read(Declared::Unknown);
        return None;
    };
    if definition.kind != DefKind::ImportBinding {
        read(Declared::Here(module, definition));
        return None;
    }
    let import = import_of(definition, side);
    if import.is_none() {
        read(Declared::Unknown);
    }
    import.map(Hop::Import)
}

fn local(module: Module, (name, side): (&str, Side), read: Reader) -> Option<Hop> {
    let symbol = module.scopes.variable_by_name(name, u32::MAX);
    settled(
        module,
        (
            &symbol.map(|symbol| module.scopes.defs(symbol)).unwrap_or_default(),
            side,
        ),
        read,
    )
}

fn exported(module: Module, view: &View, (name, side): (&str, Side), read: Reader) -> Option<Hop> {
    if passes_on(view, name) {
        return Some(Hop::PassedOn(name.to_string(), side));
    }
    if let Some(NamedExport { local: name, source }) = named_export(view, name) {
        return match source {
            Some(specifier) => Some(Hop::Import(Import { specifier, name, side })),
            None => local(module, (&name, side), read),
        };
    }
    if name != DEFAULT {
        return local(module, (name, side), read);
    }
    let value = default_export(view);
    let named = value.and_then(|value| {
        if value.is("Identifier") {
            name_of(Some(value))
        } else {
            name_of(value.node("id"))
        }
    });
    if let Some(name) = named {
        return local(module, (&name, side), read);
    }
    read(value.map_or(Declared::Unknown, |value| Declared::Default(module, value)));
    None
}

/// Reads an imported file, or notes that it cannot be read.
fn read_module<T>(file: &Path, read: impl FnOnce(Module, &View) -> T) -> Option<T> {
    let text = std::fs::read(file)
        .map(|bytes| crate::engine::encoding::typescript_lossy(&bytes))
        .ok()?;
    let answer = with_side_parsed(&file.to_string_lossy(), &text, |parsed| {
        let semantic = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(parsed.program)
            .semantic;
        let view = View::of(parsed.program, parsed.halves);
        let scopes = Scopes::of(&semantic, &view);
        read(
            Module {
                scopes: &scopes,
                path: file,
                imported: true,
            },
            &view,
        )
    });
    if answer.is_none() {
        note_unread(file);
    }
    answer
}

/// `followed`: one hop, read in the file it leads to, which gives the next one when the name comes from elsewhere.
fn followed(hop: Hop, from: &mut PathBuf, read: Reader) -> Option<Hop> {
    let modules = Modules::shared();
    let (file, name, side) = match hop {
        Hop::Import(Import { specifier, name, side }) => {
            let file = modules.followed(&specifier, from);
            if file.is_none() {
                let library = modules.names_library(&specifier, from);
                read(if library {
                    Declared::Library(&specifier)
                } else {
                    Declared::Unknown
                });
                return None;
            }
            (file, name, side)
        }
        Hop::PassedOn(name, side) => (star_source(from, &name), name, side),
    };
    let next = file.and_then(|file| {
        let next = read_module(&file, |module, view| exported(module, view, (&name, side), read));
        *from = file;
        next
    });
    if next.is_none() {
        read(Declared::Unknown);
    }
    next.flatten()
}

/// `declarationOf`: reads what the name, or the member of a namespace, stands for exactly once.
pub fn declaration_of(module: Module, node: Node, read: Reader) {
    let mut wanted = match namespace_import(module, node) {
        Some(import) => Some(Hop::Import(import)),
        None if node.is("Identifier") => settled(module, (&defs(module.scopes, node), side_of(node)), read),
        None => return read(Declared::Unknown),
    };
    let mut from = module.path.to_path_buf();
    for _ in 0..MAX_HOPS {
        let Some(hop) = wanted else { return };
        wanted = followed(hop, &mut from, read);
    }
    if wanted.is_some() {
        read(Declared::Unknown);
    }
}

/// `valueAt`: reads the type a name is stated with or the value it is set to, with the file that holds it.
pub fn value_at(module: Module, node: Node, read: &mut dyn FnMut(Module, Node)) {
    declaration_of(module, node, &mut |declared| {
        let (Declared::Here(place, _) | Declared::Default(place, _)) = declared else {
            return;
        };
        if let Some(value) = declared.value() {
            read(place, value);
        }
    });
}

/// `annotationOf`: the type written behind a name or a pattern.
pub fn annotation_of(name: Node) -> Option<Node> {
    name.node("typeAnnotation")
        .and_then(|stated| stated.node("typeAnnotation"))
}

/// `constantValue`: what a `const` name is set to.
pub fn constant_value<'s>(definition: &Def<'s>) -> Option<Node<'s>> {
    let constant = definition.node.parent().and_then(|list| list.text("kind")).as_deref() == Some("const");
    let named = definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    definition
        .node
        .node("init")
        .filter(|_| definition.kind == DefKind::Variable && constant && named)
}

impl<'c, 'a, 's> Declared<'_, 'c, 'a, 's> {
    /// The file that holds the declaration.
    pub fn place(&self) -> Option<Module<'c, 'a, 's>> {
        match self {
            Declared::Here(place, _) | Declared::Default(place, _) => Some(*place),
            _ => None,
        }
    }

    /// `valueAt`: the type a name is stated with or the value it is set to.
    fn value(&self) -> Option<Node<'s>> {
        match self {
            Declared::Default(_, value) => Some(*value),
            Declared::Here(_, definition) => annotation_of(definition.name).or_else(|| constant_value(definition)),
            _ => None,
        }
    }

    /// `functionAt`: what a called name stands for.
    pub fn called(&self) -> Option<Node<'s>> {
        match self {
            Declared::Default(_, value) => Some(*value),
            Declared::Here(_, definition) if definition.kind == DefKind::FunctionName => Some(definition.node),
            Declared::Here(_, definition) => constant_value(definition),
            _ => None,
        }
    }

    fn function(&self) -> Option<Node<'s>> {
        self.called().filter(|called| is_function_node(*called))
    }
}
