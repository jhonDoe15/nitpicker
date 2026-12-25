//! `importingName` and `importingDefault` (`fixes/edits/imports.mts`): the edit that makes an import of a package
//! available at the sites that use it, by adding it to an import of the package or adding a new import statement.
use super::Edit;
use super::edits::text_of;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::{imported_name, name_of};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;

const TERMINATED: [&str; 5] = [
    "ExpressionStatement",
    "VariableDeclaration",
    "ImportDeclaration",
    "ExportAllDeclaration",
    "TSTypeAliasDeclaration",
];

/// The name is already imported (no edit), or the edit that imports it.
pub enum ImportEdit {
    Present,
    Added(Edit),
}

impl ImportEdit {
    /// The edit that comes before the edits of the site, none when the name is there.
    pub fn edits(self) -> Vec<Edit> {
        match self {
            ImportEdit::Present => Vec::new(),
            ImportEdit::Added(edit) => vec![edit],
        }
    }
}

fn is_type_only(node: Node) -> bool {
    node.text("importKind").as_deref() == Some("type")
}

fn binds_name(declaration: Node, name: &str) -> bool {
    !is_type_only(declaration)
        && declaration.nodes("specifiers").into_iter().any(|specifier| {
            specifier.is("ImportSpecifier")
                && !is_type_only(specifier)
                && imported_name(specifier).as_deref() == Some(name)
                && specifier.node("local").and_then(|local| local.name()).as_deref() == Some(name)
        })
}

fn named_specifier_end(declaration: Node) -> Option<u32> {
    if is_type_only(declaration) {
        return None;
    }
    declaration
        .nodes("specifiers")
        .into_iter()
        .filter(|specifier| specifier.is("ImportSpecifier"))
        .last()
        .map(|specifier| specifier.end())
}

fn is_terminated(statement: &Node) -> bool {
    if statement.is("ExportNamedDeclaration") {
        return statement
            .node("declaration")
            .is_none_or(|declaration| TERMINATED.contains(&declaration.kind()));
    }
    TERMINATED.contains(&statement.kind())
}

fn default_local(declaration: Node) -> Option<String> {
    if is_type_only(declaration) {
        return None;
    }
    let specifiers = declaration.nodes("specifiers");
    let specifier = specifiers
        .iter()
        .find(|specifier| specifier.is("ImportDefaultSpecifier"))?;
    name_of(specifier.node("local"))
}

/// Where a file takes a new import.
pub struct Importer<'c, 'a, 'v> {
    context: &'c Context<'a, 'v>,
    scopes: &'c Scopes<'a, 'v>,
    program: Node<'v>,
}

impl<'c, 'a, 'v> Importer<'c, 'a, 'v> {
    /// None for a `.cjs` file, the one kind ESLint doesn't read as a module.
    pub fn of(context: &'c Context<'a, 'v>) -> Option<Importer<'c, 'a, 'v>> {
        let (view, scopes) = context.estree?;
        let module = !context.file.path.to_ascii_lowercase().ends_with(".cjs");
        module.then(|| Importer {
            context,
            scopes,
            program: view.program(),
        })
    }

    fn statement_start(&self) -> Option<u32> {
        let body = self.program.nodes("body");
        let mut directives = body.iter().filter(|statement| {
            statement.is("ExpressionStatement") && statement.has("directive") && statement.text("directive").is_some()
        });
        if let Some(last) = directives.next_back() {
            return Some(last.end());
        }
        let first = body.first()?;
        let commented = self
            .context
            .file
            .program
            .comments
            .iter()
            .any(|comment| comment.span.end <= first.start());
        (!commented).then_some(first.start())
    }

    fn new_declaration(&self, source: &str, clause: &str) -> Option<Edit> {
        let body = self.program.nodes("body");
        let declarations: Vec<Node> = body
            .iter()
            .filter(|statement| statement.is("ImportDeclaration"))
            .copied()
            .collect();
        let quote = declarations
            .first()
            .and_then(|first| first.node("source"))
            .and_then(|source| text_of(self.context, source).chars().next())
            .unwrap_or('\'');
        let sample = declarations
            .last()
            .copied()
            .or_else(|| body.iter().find(|statement| is_terminated(statement)).copied());
        let end = if sample.is_none_or(|sample| text_of(self.context, sample).ends_with(';')) {
            ";"
        } else {
            ""
        };
        let text = format!("import {clause} from {quote}{source}{quote}{end}");
        if let Some(last) = declarations.last() {
            return Some(Edit::insert(last.end(), format!("\n{text}")));
        }
        let start = self.statement_start()?;
        Some(if Some(start) == body.first().map(|first| first.start()) {
            Edit::insert(start, format!("{text}\n"))
        } else {
            Edit::insert(start, format!("\n{text}"))
        })
    }

    fn reaches_all(&self, sites: &[Node], name: &str) -> bool {
        sites.iter().all(|site| {
            self.scopes.find_by_name(name, *site).is_some_and(|variable| {
                self.scopes
                    .defs(variable)
                    .iter()
                    .all(|definition| definition.kind == DefKind::ImportBinding)
            })
        })
    }

    fn is_free_name(&self, name: &str) -> bool {
        let declared = self.program.subtree().any(|node| {
            node.is("Identifier")
                && node.name().as_deref() == Some(name)
                && self.scopes.variable_named(node).is_some_and(|symbol| {
                    self.scopes
                        .defs(symbol)
                        .iter()
                        .any(|definition| definition.name == node)
                })
        });
        !declared && self.scopes.through(name).is_empty()
    }

    /// The imports of the program that load one of the sources.
    fn imports_of(&self, sources: &[&str]) -> Vec<Node<'v>> {
        let body = self.program.nodes("body").into_iter();
        body.filter(|statement| {
            statement.is("ImportDeclaration")
                && statement
                    .node("source")
                    .and_then(|source| source.text("value"))
                    .is_some_and(|value| sources.contains(&value.as_ref()))
        })
        .collect()
    }

    /// `importingName`.
    pub fn name(&self, sources: &[&str], name: &str, sites: &[Node]) -> Option<ImportEdit> {
        let own = self.imports_of(sources);
        if own.iter().any(|declaration| binds_name(*declaration, name)) {
            return self.reaches_all(sites, name).then_some(ImportEdit::Present);
        }
        if !self.is_free_name(name) {
            return None;
        }
        if let Some(end) = own.iter().find_map(|declaration| named_specifier_end(*declaration)) {
            return Some(ImportEdit::Added(Edit::insert(end, format!(", {name}"))));
        }
        self.new_declaration(sources.first()?, &format!("{{ {name} }}"))
            .map(ImportEdit::Added)
    }

    /// `importingDefault`: the local name of the default import, and its edit.
    pub fn default(&self, sources: &[&str], name: &str, sites: &[Node]) -> Option<(String, ImportEdit)> {
        let own = self.imports_of(sources);
        if let Some(local) = own.iter().find_map(|declaration| default_local(*declaration)) {
            return self.reaches_all(sites, &local).then_some((local, ImportEdit::Present));
        }
        if !self.is_free_name(name) {
            return None;
        }
        let edit = self.new_declaration(sources.first()?, name)?;
        Some((name.to_string(), ImportEdit::Added(edit)))
    }
}
