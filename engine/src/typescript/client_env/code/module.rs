//! One parsed module: what its names stand for, and which expressions are the environment object.
use super::super::apps::Bundler;
use crate::typescript::ParsedFile;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::ast::{Expression, Statement, StaticMemberExpression};
use oxc_semantic::SymbolId;
use oxc_span::Span;
use std::ops::Deref;

const SERVER_MODULES: [&str; 2] = ["server-only", "next/headers"];

pub struct Module<'b> {
    pub parsed: &'b ParsedFile<'b>,
    nodes: Nodes<'b>,
    bundler: Bundler,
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
        _ => None,
    }
}

impl<'b> Module<'b> {
    pub fn of(parsed: &'b ParsedFile<'b>, bundler: Bundler) -> Module<'b> {
        Module { parsed, nodes: Nodes::of(parsed.program), bundler }
    }

    pub fn has_directive(&self, wanted: &str) -> bool {
        self.parsed.program.directives.iter().any(|directive| directive.directive.as_str() == wanted)
    }

    /// Next.js never puts the module into browser code: it is a server action file or names a server-only package.
    pub fn is_server_module(&self) -> bool {
        let imports_server = self.parsed.program.body.iter().any(|statement| match statement {
            Statement::ImportDeclaration(import) => {
                !import.import_kind.is_type()
                    && import.source.value.as_str().is_some_and(|source| SERVER_MODULES.contains(&source))
            }
            _ => false,
        });
        imports_server || self.has_directive("use server")
    }

    pub fn is_top_level(&self, symbol: SymbolId) -> bool {
        let scoping = self.semantic.scoping();
        scoping.symbol_scope_id(symbol) == scoping.root_scope_id()
    }

    /// `process.env` in a Next.js app, `import.meta.env` in a Vite one, as written.
    pub fn is_env_member(&self, member: &StaticMemberExpression) -> bool {
        let owner = match (member.object.get_inner_expression(), self.bundler) {
            (Expression::Identifier(process), Bundler::Next) => {
                process.name == "process" && self.symbol(process).is_none_or(|symbol| self.is_import(symbol))
            }
            (Expression::ImportMeta(_), Bundler::Vite) => true,
            _ => false,
        };
        owner && member.property.name == "env"
    }

    fn is_import(&self, symbol: SymbolId) -> bool {
        self.semantic.scoping().symbol_flags(symbol).is_import()
    }

    fn is_env_text(&self, expression: &Expression) -> bool {
        matches!(expression.get_inner_expression(), Expression::StaticMemberExpression(member) if self.is_env_member(member))
    }

    /// The expression is the environment object, or a variable that holds it.
    pub fn is_env(&self, expression: &Expression) -> bool {
        let named = match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.initializer(identifier),
            _ => None,
        };
        self.is_env_text(expression) || named.is_some_and(|init| self.is_env_text(init))
    }

    pub fn place(&self, span: Span) -> (usize, usize) {
        let lines = &self.parsed.lines;
        (lines.line(span.start) as usize, lines.column_utf16(self.parsed.text, span.start) as usize + 1)
    }
}
