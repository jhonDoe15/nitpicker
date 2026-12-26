//! One parsed module: which library or project function a name stands for.
use super::changes::assigned;
use crate::typescript::ParsedFile;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, AssignmentTarget, BindingPattern, Class, Expression, FormalParameters, IdentifierReference, PropertyKey,
    StaticMemberExpression,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::Span;
use std::ops::Deref;
use std::path::{Path, PathBuf};

pub const WHOLE: &str = "*";
pub const DEFAULT: &str = "default";

pub struct Module<'b> {
    nodes: Nodes<'b>,
    pub parsed: &'b ParsedFile<'b>,
    pub file: PathBuf,
}

impl<'b> Deref for Module<'b> {
    type Target = Nodes<'b>;

    fn deref(&self) -> &Nodes<'b> {
        &self.nodes
    }
}

/// A function written in the module.
#[derive(Clone, Copy)]
pub enum Function<'b> {
    Plain(&'b oxc_ast::ast::Function<'b>),
    Arrow(&'b oxc_ast::ast::ArrowFunctionExpression<'b>),
}

impl<'b> Function<'b> {
    pub fn of(kind: AstKind<'b>) -> Option<Function<'b>> {
        match kind {
            AstKind::Function(function) => Some(Function::Plain(function)),
            AstKind::ArrowFunctionExpression(arrow) => Some(Function::Arrow(arrow)),
            _ => None,
        }
    }

    pub fn written(expression: &'b Expression<'b>) -> Option<Function<'b>> {
        match expression.get_inner_expression() {
            Expression::FunctionExpression(function) => Some(Function::Plain(function)),
            Expression::ArrowFunctionExpression(arrow) => Some(Function::Arrow(arrow)),
            _ => None,
        }
    }

    pub fn span(self) -> Span {
        match self {
            Function::Plain(function) => function.span,
            Function::Arrow(arrow) => arrow.span,
        }
    }

    pub fn start(self) -> u32 {
        self.span().start
    }

    pub fn params(self) -> &'b FormalParameters<'b> {
        match self {
            Function::Plain(function) => &function.params,
            Function::Arrow(arrow) => &arrow.params,
        }
    }
}

pub fn literal(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str().map(String::from),
        _ => None,
    }
}

pub fn key_name(key: &PropertyKey) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(name) => Some(name.name.to_string()),
        PropertyKey::PrivateIdentifier(name) => Some(format!("#{}", name.name)),
        PropertyKey::StringLiteral(name) => name.value.as_str().map(String::from),
        _ => None,
    }
}

/// The module that `require('source')` or `await import('source')` names.
pub fn required(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::CallExpression(call) => {
            let is_require = matches!(&call.callee, Expression::Identifier(callee) if callee.name == "require");
            call.arguments
                .first()
                .and_then(Argument::as_expression)
                .filter(|_| is_require)
                .and_then(literal)
        }
        Expression::AwaitExpression(awaited) => match awaited.argument.get_inner_expression() {
            Expression::ImportExpression(import) => literal(&import.source),
            _ => None,
        },
        _ => None,
    }
}

impl<'b> Module<'b> {
    pub fn of(parsed: &'b ParsedFile<'b>, file: &Path) -> Module<'b> {
        Module {
            nodes: Nodes::of(parsed.program),
            parsed,
            file: file.to_path_buf(),
        }
    }

    pub fn kind(&self, id: NodeId) -> AstKind<'b> {
        self.semantic.nodes().kind(id)
    }

    pub fn parent(&self, id: NodeId) -> NodeId {
        self.semantic.nodes().parent_id(id)
    }

    /// What a name is declared as; of the overloads of a function, the one that holds its code.
    pub fn declaration(&self, symbol: SymbolId) -> AstKind<'b> {
        let again = self
            .semantic
            .scoping()
            .symbol_redeclarations(symbol)
            .iter()
            .map(|again| self.kind(again.declaration));
        let mut written = again.filter(|kind| matches!(kind, AstKind::Function(function) if function.body.is_some()));
        written.next().unwrap_or_else(|| self.nodes.declaration(symbol))
    }

    /// The module a name comes from, and what it is called there; `*` for the whole module.
    pub fn imported(&self, identifier: &IdentifierReference) -> Option<(String, String)> {
        let symbol = self.symbol(identifier)?;
        self.imported_symbol(symbol)
    }

    pub fn imported_symbol(&self, symbol: SymbolId) -> Option<(String, String)> {
        let id = self.semantic.scoping().symbol_declaration(symbol);
        let source = || match self.kind(self.parent(id)) {
            AstKind::ImportDeclaration(import) => import.source.value.as_str().map(String::from),
            _ => None,
        };
        match self.kind(id) {
            AstKind::ImportSpecifier(specifier) => Some((source()?, specifier.imported.name().to_string())),
            AstKind::ImportDefaultSpecifier(_) => Some((source()?, DEFAULT.to_string())),
            AstKind::ImportNamespaceSpecifier(_) => Some((source()?, WHOLE.to_string())),
            AstKind::VariableDeclarator(declarator) => {
                let source = required(declarator.init.as_ref()?)?;
                match &declarator.id {
                    BindingPattern::BindingIdentifier(_) => Some((source, WHOLE.to_string())),
                    BindingPattern::ObjectPattern(pattern) => {
                        let property = pattern.properties.iter().find(|property| {
                            let bound = property.value.get_binding_identifier();
                            bound.is_some_and(|bound| bound.symbol_id.get() == Some(symbol))
                        })?;
                        Some((source, key_name(&property.key)?))
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The module and the name of a function that a call names, as in `join(..)`, `path.join(..)` or
    /// `path.posix.join(..)`.
    pub fn library_call(&self, callee: &Expression) -> Option<(String, String)> {
        match callee.get_inner_expression() {
            Expression::Identifier(identifier) => self.imported(identifier),
            Expression::StaticMemberExpression(member) => {
                Some((self.library_member(member)?, member.property.name.to_string()))
            }
            _ => None,
        }
    }

    /// The module that a member such as `path.sep` or `path.posix.sep` belongs to.
    pub fn library_member(&self, member: &StaticMemberExpression) -> Option<String> {
        let mut owner = member.object.get_inner_expression();
        while let Expression::StaticMemberExpression(inner) = owner {
            owner = inner.object.get_inner_expression();
        }
        match owner {
            Expression::Identifier(owner) => self.imported(owner).map(|(source, _)| source),
            other => required(other),
        }
    }

    /// The values assigned to a variable after its declaration, when each is assigned by `=`, `??=` or the like.
    pub fn assignments(&self, symbol: SymbolId) -> Option<Vec<&'b Expression<'b>>> {
        let writes = self
            .semantic
            .scoping()
            .get_resolved_references(symbol)
            .filter(|each| each.is_write());
        let values = writes.map(|write| match self.kind(self.parent(write.node_id())) {
            AstKind::AssignmentExpression(assignment)
                if matches!(assignment.left, AssignmentTarget::AssignmentTargetIdentifier(_)) =>
            {
                assigned(assignment.operator, &assignment.right)
            }
            _ => None,
        });
        values.collect()
    }

    /// The function that a name of the module is declared as.
    pub fn function_of(&self, symbol: SymbolId) -> Option<Function<'b>> {
        match self.declaration(symbol) {
            AstKind::Function(function) => Some(Function::Plain(function)),
            AstKind::VariableDeclarator(declarator) => Function::written(declarator.init.as_ref()?),
            _ => None,
        }
    }

    /// The value of a name that is declared with it by `const`.
    pub fn constant(&self, symbol: SymbolId) -> Option<&'b Expression<'b>> {
        let AstKind::VariableDeclarator(declarator) = self.declaration(symbol) else {
            return None;
        };
        let AstKind::VariableDeclaration(whole) = self.kind(self.parent(declarator.node_id.get())) else {
            return None;
        };
        declarator.id.get_binding_identifier()?;
        declarator.init.as_ref().filter(|_| whole.kind.is_const())
    }

    /// The class around a node.
    pub fn class_around(&self, id: NodeId) -> Option<&'b Class<'b>> {
        self.semantic.nodes().ancestor_kinds(id).find_map(|kind| match kind {
            AstKind::Class(class) => Some(class),
            _ => None,
        })
    }

    /// The values that a function answers with, or yields.
    pub fn answers(&self, function: Function<'b>) -> Vec<&'b Expression<'b>> {
        let (id, span) = match function {
            Function::Plain(plain) => (plain.node_id.get(), plain.span),
            Function::Arrow(arrow) => {
                if let Some(answer) = arrow.body.as_expression() {
                    return vec![answer];
                }
                (arrow.node_id.get(), arrow.span)
            }
        };
        let own = self.within(span).filter_map(|(at, kind)| {
            let answer = match kind {
                AstKind::ReturnStatement(answer) => answer.argument.as_ref(),
                AstKind::YieldExpression(answer) => answer.argument.as_ref(),
                _ => None,
            };
            answer.filter(|_| self.function(at) == Some(id))
        });
        own.collect()
    }

    /// Whether the function is called by its name in its own code.
    pub fn calls_itself(&self, function: Function<'b>) -> bool {
        self.within(function.span()).any(|(_, kind)| {
            let AstKind::CallExpression(call) = kind else {
                return false;
            };
            let Expression::Identifier(callee) = call.callee.get_inner_expression() else {
                return false;
            };
            let named = self.symbol(callee).and_then(|symbol| self.function_of(symbol));
            named.is_some_and(|named| named.start() == function.start())
        })
    }

    /// Whether a name only stands for one of the run, as in `declare const require: NodeRequire`.
    pub fn is_ambient(&self, symbol: SymbolId) -> bool {
        let id = self.semantic.scoping().symbol_declaration(symbol);
        match (self.kind(id), self.kind(self.parent(id))) {
            (AstKind::Function(function), _) => function.declare,
            (_, AstKind::VariableDeclaration(variables)) => variables.declare,
            _ => false,
        }
    }
}

pub fn is_named(key: &PropertyKey, name: &str) -> bool {
    match key {
        PropertyKey::StaticIdentifier(key) => key.name == name,
        other => key_name(other).as_deref() == Some(name),
    }
}
