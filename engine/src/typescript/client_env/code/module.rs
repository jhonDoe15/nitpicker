use super::super::apps::names::Source;
use super::super::apps::writes::Writes;
use super::super::apps::{App, Bundler};
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, is_builtin};
use crate::typescript::row_fetches::find::export_name;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, ImportDeclaration, ImportDeclarationSpecifier, Statement};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Deref;
use std::path::Path;

const SERVER_MODULES: [&str; 2] = ["server-only", "next/headers"];

pub struct Module<'b> {
    pub parsed: &'b ParsedFile<'b>,
    nodes: Nodes<'b>,
    bundler: Bundler,
    /// Whether reads of `process.env` count here: in a Vite app only what `index.html` reaches.
    process: bool,
    /// The same, before what the project provides: what a module that this one asks has to go by.
    pub asks_process: bool,
    /// Whether TypeScript removes an import that nothing uses.
    drops_unused: bool,
    writes: Writes,
    /// Which local functions only the server calls, as far as that is worked out.
    pub skipped: RefCell<HashMap<SymbolId, bool>>,
}

/// The environment object: where it comes from, and whether even public names are missing from it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Env {
    pub source: Source,
    pub is_emptied: bool,
}

impl<'b> Deref for Module<'b> {
    type Target = Nodes<'b>;

    fn deref(&self) -> &Nodes<'b> {
        &self.nodes
    }
}

pub fn literal(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str().map(String::from),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            template.quasis.first().map(|quasi| quasi.value.raw.to_string())
        }
        _ => None,
    }
}

/// The object and the written name of `object.name` and `object['name']`.
pub fn member<'x, 'b>(expression: &'x Expression<'b>) -> Option<(&'x Expression<'b>, String)> {
    match expression.get_inner_expression() {
        Expression::StaticMemberExpression(member) => Some((&member.object, member.property.name.to_string())),
        Expression::ComputedMemberExpression(member) => Some((&member.object, literal(&member.expression)?)),
        _ => None,
    }
}

fn is_process_module(source: &str) -> bool {
    matches!(source, "process" | "node:process")
}

impl<'b> Module<'b> {
    pub fn of(parsed: &'b ParsedFile<'b>, app: &App, asks_process: bool) -> Module<'b> {
        let file = Path::new(parsed.path);
        let is_typed = file
            .extension()
            .is_some_and(|ending| ["ts", "tsx", "mts", "cts"].iter().any(|ts| ending == *ts));
        Module {
            parsed,
            nodes: Nodes::of(parsed.program),
            bundler: app.bundler,
            process: asks_process && !(app.bundler == Bundler::Vite && app.provides_process()),
            asks_process,
            drops_unused: is_typed && !Modules::shared().keeps_unused_imports(file),
            writes: Writes::of(parsed.text),
            skipped: RefCell::default(),
        }
    }

    /// The code itself gives the variable a value, so a read may find one.
    pub fn fills(&self, app: &App, name: &str) -> bool {
        self.writes.fills(name) || app.writes().fills(name)
    }

    /// The compiler removes the imported name: nothing uses it, or only types do.
    pub fn is_dropped(&self, symbol: SymbolId) -> bool {
        let mut references = self.semantic.scoping().get_resolved_references(symbol).peekable();
        match references.peek() {
            Some(_) => references.all(|reference| !reference.flags().is_value()),
            None => self.drops_unused,
        }
    }

    /// Where code uses the name, other than in a type such as `typeof name`.
    pub fn value_uses(&self, symbol: SymbolId) -> impl Iterator<Item = NodeId> + '_ {
        let references = self.semantic.scoping().get_resolved_references(symbol);
        references
            .filter(|reference| reference.flags().is_value())
            .map(oxc_semantic::Reference::node_id)
    }

    pub fn has_directive(&self, wanted: &str) -> bool {
        self.parsed
            .program
            .directives
            .iter()
            .any(|directive| directive.directive.as_str() == wanted)
    }

    /// Next.js never puts the module into browser code: it is a server action file, or it names a server-only
    /// package or a module that only Node has.
    pub fn is_server_module(&self) -> bool {
        let is_server =
            |source: &str| SERVER_MODULES.contains(&source) || is_builtin(source) && !is_process_module(source);
        let imports_server = self.parsed.program.body.iter().any(|statement| match statement {
            Statement::ImportDeclaration(import) => {
                !self.is_type_import(import) && import.source.value.as_str().is_some_and(is_server)
            }
            _ => false,
        });
        self.bundler == Bundler::Next && (imports_server || self.has_directive("use server"))
    }

    /// TypeScript removes the import: it says `type`, or no code uses a name it brings.
    pub fn is_type_import(&self, import: &ImportDeclaration) -> bool {
        if import.import_kind.is_type() {
            return true;
        }
        let Some(specifiers) = import.specifiers.as_ref().filter(|specifiers| !specifiers.is_empty()) else {
            return false;
        };
        specifiers.iter().all(|specifier| {
            let (local, is_marked) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => (&named.local, named.import_kind.is_type()),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => (&default.local, false),
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(all) => (&all.local, false),
            };
            is_marked || local.symbol_id.get().is_some_and(|symbol| self.is_dropped(symbol))
        })
    }

    pub fn is_top_level(&self, symbol: SymbolId) -> bool {
        let scoping = self.semantic.scoping();
        scoping.symbol_scope_id(symbol) == scoping.root_scope_id()
    }

    pub fn is_import(&self, symbol: SymbolId) -> bool {
        self.semantic.scoping().symbol_flags(symbol).is_import()
    }

    /// The module a name is imported from, and the name it has there.
    pub fn imported(&self, symbol: SymbolId) -> Option<(&'b str, String)> {
        let specifier = self.semantic.scoping().symbol_declaration(symbol);
        let name = match self.semantic.nodes().kind(specifier) {
            AstKind::ImportSpecifier(named) => export_name(&named.imported)?.to_string(),
            AstKind::ImportDefaultSpecifier(_) => "default".to_string(),
            AstKind::ImportNamespaceSpecifier(_) => "*".to_string(),
            _ => return None,
        };
        let AstKind::ImportDeclaration(import) = self.semantic.nodes().parent_kind(specifier) else {
            return None;
        };
        Some((import.source.value.as_str()?, name))
    }

    /// `process`, as the global or as the default import of the `process` module.
    fn is_process(&self, expression: &Expression) -> bool {
        let Expression::Identifier(process) = expression.get_inner_expression() else {
            return false;
        };
        process.name == "process" && self.symbol(process).is_none_or(|symbol| self.is_import(symbol))
    }

    /// `process.env` or `import.meta.env`, as written.
    fn written_env(&self, expression: &Expression) -> Option<Source> {
        let (object, name) = member(expression)?;
        self.env_member(object, &name)
    }

    pub fn env_member(&self, object: &Expression, name: &str) -> Option<Source> {
        if name != "env" {
            return None;
        }
        match object.get_inner_expression() {
            Expression::ImportMeta(_) if self.bundler == Bundler::Vite => Some(Source::ImportMeta),
            _ => (self.process && self.is_process(object)).then_some(Source::Process),
        }
    }

    /// A name that stands for the environment object: `const env = process.env`, `const { env } = process` or
    /// `import { env } from 'process'`.
    fn named_env(&self, symbol: SymbolId) -> Option<Env> {
        if let Some((source, name)) = self.imported(symbol) {
            let empty = self.process && name == "env" && is_process_module(source);
            return empty.then_some(Env {
                source: Source::Process,
                is_emptied: true,
            });
        }
        let declarator = self
            .declarator(symbol)
            .filter(|_| !self.semantic.scoping().symbol_is_mutated(symbol))?;
        let init = declarator.init.as_ref()?;
        let source = match &declarator.id {
            BindingPattern::BindingIdentifier(_) => self.written_env(init)?,
            BindingPattern::ObjectPattern(pattern) => {
                let taken = pattern.properties.iter().any(|property| {
                    property.key.static_name().is_some_and(|key| key == "env")
                        && property
                            .value
                            .get_binding_identifier()
                            .and_then(|id| id.symbol_id.get())
                            == Some(symbol)
                });
                (taken && self.process && self.is_process(init)).then_some(Source::Process)?
            }
            _ => return None,
        };
        Some(Env {
            source,
            is_emptied: false,
        })
    }

    /// The expression is the environment object, or a name that holds it.
    pub fn env(&self, expression: &Expression) -> Option<Env> {
        if let Some(source) = self.written_env(expression) {
            return Some(Env {
                source,
                is_emptied: false,
            });
        }
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.named_env(self.symbol(identifier)?),
            _ => None,
        }
    }

    pub fn holds_env(&self, symbol: SymbolId) -> bool {
        self.named_env(symbol).is_some()
    }

    pub fn written(&self, expression: &Expression) -> Option<Source> {
        self.written_env(expression)
    }

    pub fn place(&self, span: Span) -> (usize, usize) {
        let lines = &self.parsed.lines;
        (
            lines.line(span.start) as usize,
            lines.column_utf16(self.parsed.text, span.start) as usize + 1,
        )
    }

    pub fn span(&self, id: oxc_semantic::NodeId) -> Span {
        self.semantic.nodes().kind(id).span()
    }
}
