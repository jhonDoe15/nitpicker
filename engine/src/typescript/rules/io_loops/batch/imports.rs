//! `importingName`: the edit that makes a named import of a package available at the sites that use it, by
//! adding it to an import of the package or adding a new import statement.
use super::Ask;
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use std::borrow::Cow;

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

fn imported_name(specifier: Node) -> Option<String> {
    let imported = specifier.node("imported")?;
    if imported.is("Identifier") {
        imported.name().map(Cow::into_owned)
    } else {
        imported.text("value").map(Cow::into_owned)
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

impl Ask<'_, '_, '_> {
    fn statement_start(&self, program: Node) -> Option<u32> {
        let body = program.nodes("body");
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

    fn new_declaration(&self, program: Node, source: &str, clause: &str) -> Option<Edit> {
        let body = program.nodes("body");
        let declarations: Vec<Node> = body
            .iter()
            .filter(|statement| statement.is("ImportDeclaration"))
            .copied()
            .collect();
        let quote = declarations
            .first()
            .and_then(|first| first.node("source"))
            .and_then(|source| self.source(source).chars().next())
            .unwrap_or('\'');
        let sample = declarations
            .last()
            .copied()
            .or_else(|| body.iter().find(|statement| is_terminated(statement)).copied());
        let end = if sample.is_none_or(|sample| self.source(sample).ends_with(';')) {
            ";"
        } else {
            ""
        };
        let text = format!("import {clause} from {quote}{source}{quote}{end}");
        if let Some(last) = declarations.last() {
            return Some(Edit::insert(last.end(), format!("\n{text}")));
        }
        let start = self.statement_start(program)?;
        Some(if Some(start) == body.first().map(Node::start) {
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

    fn is_free_name(&self, program: Node, name: &str) -> bool {
        let declared = program.subtree().any(|node| {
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

    /// `importingName`.
    pub fn importing_name(&self, sources: &[&str], name: &str, sites: &[Node]) -> Option<ImportEdit> {
        if !self.module {
            return None;
        }
        let program = self.program;
        let own: Vec<Node> = program
            .nodes("body")
            .into_iter()
            .filter(|statement| {
                statement.is("ImportDeclaration")
                    && statement
                        .node("source")
                        .and_then(|source| source.text("value"))
                        .is_some_and(|value| sources.contains(&value.as_ref()))
            })
            .collect();
        if own.iter().any(|declaration| binds_name(*declaration, name)) {
            return self.reaches_all(sites, name).then_some(ImportEdit::Present);
        }
        if !self.is_free_name(program, name) {
            return None;
        }
        if let Some(end) = own.iter().find_map(|declaration| named_specifier_end(*declaration)) {
            return Some(ImportEdit::Added(Edit::insert(end, format!(", {name}"))));
        }
        self.new_declaration(program, sources.first()?, &format!("{{ {name} }}"))
            .map(ImportEdit::Added)
    }
}
