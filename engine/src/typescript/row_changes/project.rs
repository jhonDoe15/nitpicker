//! The parsed files of a project, their exports, and the file that an import stands for.
use crate::typescript::ParsedFile;
use crate::typescript::resolve::Modules;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub enum Exported<'a> {
    Value(&'a Expression<'a>),
    Name(&'a str),
    Declared(NodeId),
    From(&'a str, Option<&'a str>),
}

pub struct File<'a> {
    pub relative: String,
    pub path: PathBuf,
    pub parsed: &'a ParsedFile<'a>,
    pub nodes: Nodes<'a>,
    exports: HashMap<String, Exported<'a>>,
    stars: Vec<&'a str>,
    /// `module.exports` is set as a whole, which is what `require` then gives.
    pub whole: bool,
    spans: HashMap<(u32, u32), NodeId>,
}

pub struct Project<'a> {
    pub files: Vec<File<'a>>,
    by_path: HashMap<PathBuf, usize>,
}

const DEFAULT: &str = "default";

fn assigned_export<'a>(target: &'a AssignmentTarget<'a>) -> Option<&'a str> {
    let AssignmentTarget::StaticMemberExpression(member) = target else {
        return None;
    };
    let name = member.property.name.as_str();
    match &member.object {
        Expression::Identifier(object) if object.name == "module" && name == "exports" => Some(DEFAULT),
        Expression::Identifier(object) if object.name == "exports" => Some(name),
        Expression::StaticMemberExpression(inner) if inner.property.name == "exports" => {
            matches!(&inner.object, Expression::Identifier(object) if object.name == "module").then_some(name)
        }
        _ => None,
    }
}

impl<'a> File<'a> {
    pub fn new(relative: String, path: PathBuf, parsed: &'a ParsedFile<'a>) -> File<'a> {
        let nodes = Nodes::of(parsed.program);
        let mut spans = HashMap::new();
        for node in nodes.semantic.nodes() {
            let span = node.kind().span();
            spans.insert((span.start, span.end), node.id());
        }
        let mut file = File {
            relative,
            path,
            parsed,
            nodes,
            exports: HashMap::new(),
            stars: Vec::new(),
            whole: false,
            spans,
        };
        file.read_exports();
        file
    }

    /// The innermost node that covers exactly this span.
    pub fn id(&self, span: Span) -> Option<NodeId> {
        self.spans.get(&(span.start, span.end)).copied()
    }

    pub fn kind(&self, id: NodeId) -> AstKind<'a> {
        self.nodes.semantic.nodes().kind(id)
    }

    pub fn all(&self) -> impl Iterator<Item = (NodeId, AstKind<'a>)> + '_ {
        self.nodes.semantic.nodes().iter().map(|node| (node.id(), node.kind()))
    }

    fn export(&mut self, name: &str, exported: Exported<'a>) {
        self.exports.insert(name.to_string(), exported);
    }

    fn read_exports(&mut self) {
        for statement in &self.parsed.program.body {
            match statement {
                Statement::ExportDeclaration(export) => {
                    let span = export.declaration.span();
                    let Some(id) = self.id(span) else { continue };
                    match &export.declaration {
                        oxc_ast::ast::Declaration::VariableDeclaration(variables) => {
                            for declarator in &variables.declarations {
                                for name in declarator.id.get_binding_identifiers() {
                                    self.export(&name.name, Exported::Name(name.name.as_str()));
                                }
                            }
                        }
                        oxc_ast::ast::Declaration::FunctionDeclaration(function) => {
                            if let Some(name) = &function.id {
                                self.export(&name.name, Exported::Declared(id));
                            }
                        }
                        oxc_ast::ast::Declaration::ClassDeclaration(class) => {
                            if let Some(name) = &class.id {
                                self.export(&name.name, Exported::Declared(id));
                            }
                        }
                        _ => {}
                    }
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in &export.specifiers {
                        let exported = specifier.exported.name();
                        let local = specifier.local.name();
                        if let Some(name) = self.names_in_program(&local) {
                            self.export(&exported, Exported::Name(name));
                        }
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    let source = export.source.value.as_str().unwrap_or_default();
                    for specifier in &export.specifiers {
                        let name = specifier.local.name();
                        let name = self
                            .parsed
                            .text
                            .get(specifier.local.span().start as usize..)
                            .filter(|text| text.starts_with(&*name))
                            .map(|text| &text[..name.len()]);
                        self.export(&specifier.exported.name(), Exported::From(source, name));
                    }
                }
                Statement::ExportAllDeclaration(export) if export.exported.is_none() => {
                    self.stars.push(export.source.value.as_str().unwrap_or_default());
                }
                Statement::ExportDefaultDeclaration(export) => {
                    if let Some(value) = export.declaration.as_expression() {
                        self.export(DEFAULT, Exported::Value(value));
                    } else if let Some(id) = self.id(export.declaration.span()) {
                        self.export(DEFAULT, Exported::Declared(id));
                    }
                }
                Statement::ExpressionStatement(statement) => {
                    let mut value = &statement.expression;
                    while let Expression::AssignmentExpression(assignment) = value {
                        if let Some(name) = assigned_export(&assignment.left) {
                            self.whole |= name == DEFAULT;
                            self.export(name, Exported::Value(&assignment.right));
                        }
                        value = &assignment.right;
                    }
                }
                _ => {}
            }
        }
    }

    fn names_in_program(&self, name: &str) -> Option<&'a str> {
        let symbol = self.root_symbol(name)?;
        Some(self.nodes.semantic.scoping().symbol_name(symbol)).and_then(|found| {
            let start = self.nodes.semantic.scoping().symbol_span(symbol).start as usize;
            self.parsed.text.get(start..start + found.len())
        })
    }

    pub fn root_symbol(&self, name: &str) -> Option<SymbolId> {
        let scoping = self.nodes.semantic.scoping();
        let root = scoping.root_scope_id();
        scoping
            .iter_bindings_in(root)
            .find(|symbol| scoping.symbol_name(*symbol) == name)
    }

    pub fn exported(&self, name: &str) -> Option<Exported<'a>> {
        self.exports.get(name).copied()
    }

    pub fn stars(&self) -> &[&'a str] {
        &self.stars
    }
}

impl<'a> Project<'a> {
    pub fn new(files: Vec<File<'a>>) -> Project<'a> {
        let by_path = files
            .iter()
            .enumerate()
            .map(|(index, file)| (file.path.clone(), index))
            .collect();
        Project { files, by_path }
    }

    /// The file of the project that `source`, written in file `from`, stands for.
    pub fn imported(&self, from: usize, source: &str) -> Option<usize> {
        let containing = &self.files[from].path;
        let found = Modules::shared().followed(source, containing);
        if let Some(index) = found.and_then(|found| self.by_path.get(&found).copied()) {
            return Some(index);
        }
        if !source.starts_with('.') {
            return None;
        }
        let mut base = containing.parent()?.to_path_buf();
        for part in source.split('/') {
            match part {
                "." | "" => {}
                ".." => {
                    base.pop();
                }
                name => base.push(name),
            }
        }
        let beside = |ending: &str| {
            let mut name = base.clone().into_os_string();
            name.push(ending);
            self.by_path.get(&PathBuf::from(name)).copied()
        };
        [
            "",
            ".ts",
            ".tsx",
            ".js",
            ".jsx",
            ".mjs",
            ".cjs",
            "/index.ts",
            "/index.js",
        ]
        .into_iter()
        .find_map(beside)
    }
}
