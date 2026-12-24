//! One parsed module: what its names stand for, and which expressions are the environment object.
use super::super::apps::Bundler;
use crate::typescript::ParsedFile;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, Expression, IdentifierReference, ModuleExportName, Statement, StaticMemberExpression,
    VariableDeclarator,
};
use oxc_semantic::{NodeId, Semantic, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, Span};

const SERVER_MODULES: [&str; 2] = ["server-only", "next/headers"];

pub struct Module<'b> {
    pub parsed: &'b ParsedFile<'b>,
    pub semantic: Semantic<'b>,
    bundler: Bundler,
    /// Every node, by where it starts.
    ordered: Vec<(u32, NodeId)>,
}

pub fn export_name<'b>(name: &'b ModuleExportName) -> Option<&'b str> {
    match name {
        ModuleExportName::StringLiteral(literal) => literal.value.as_str(),
        ModuleExportName::IdentifierName(identifier) => Some(identifier.name.as_str()),
        ModuleExportName::IdentifierReference(identifier) => Some(identifier.name.as_str()),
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
        let built = SemanticBuilder::new().with_build_nodes(true).build(parsed.program);
        let mut ordered: Vec<(u32, NodeId)> =
            built.semantic.nodes().iter().map(|node| (node.kind().span().start, node.id())).collect();
        ordered.sort_by_key(|(start, _)| *start);
        Module { parsed, semantic: built.semantic, bundler, ordered }
    }

    /// The nodes of a piece of code.
    pub fn within(&self, region: Span) -> impl Iterator<Item = (NodeId, AstKind<'b>)> + '_ {
        let from = self.ordered.partition_point(|(start, _)| *start < region.start);
        let inside = self.ordered[from..].iter().take_while(move |(start, _)| *start <= region.end);
        inside
            .map(|(_, id)| (*id, self.semantic.nodes().kind(*id)))
            .filter(move |(_, kind)| kind.span().end <= region.end)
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

    pub fn symbol(&self, identifier: &IdentifierReference) -> Option<SymbolId> {
        let reference = identifier.reference_id.get()?;
        self.semantic.scoping().get_reference(reference).symbol_id()
    }

    pub fn is_top_level(&self, symbol: SymbolId) -> bool {
        let scoping = self.semantic.scoping();
        scoping.symbol_scope_id(symbol) == scoping.root_scope_id()
    }

    pub fn declaration(&self, symbol: SymbolId) -> AstKind<'b> {
        self.semantic.nodes().kind(self.semantic.scoping().symbol_declaration(symbol))
    }

    pub fn declarator(&self, symbol: SymbolId) -> Option<&'b VariableDeclarator<'b>> {
        match self.declaration(symbol) {
            AstKind::VariableDeclarator(declarator) => Some(declarator),
            _ => None,
        }
    }

    /// What a plain variable is set to where it is declared.
    pub fn initializer(&self, identifier: &IdentifierReference) -> Option<&'b Expression<'b>> {
        let symbol = self.symbol(identifier).filter(|symbol| !self.semantic.scoping().symbol_is_mutated(*symbol))?;
        let declarator = self.declarator(symbol)?;
        let plain = matches!(declarator.id, BindingPattern::BindingIdentifier(_));
        declarator.init.as_ref().filter(|_| plain)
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

    /// The parent, past parentheses, type assertions and optional chains.
    pub fn above(&self, id: NodeId) -> (NodeId, AstKind<'b>) {
        let nodes = self.semantic.nodes();
        let mut found = nodes.parent_node(id);
        while matches!(
            found.kind(),
            AstKind::ParenthesizedExpression(_)
                | AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::ChainExpression(_)
        ) {
            found = nodes.parent_node(found.id());
        }
        (found.id(), found.kind())
    }

    pub fn place(&self, span: Span) -> (usize, usize) {
        let lines = &self.parsed.lines;
        (lines.line(span.start) as usize, lines.column_utf16(self.parsed.text, span.start) as usize + 1)
    }
}
