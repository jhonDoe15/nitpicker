//! One parsed module: which library or project function a name stands for.
use crate::typescript::ParsedFile;
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, AssignmentTarget, BindingPattern, Expression, FormalParameters, IdentifierReference, PropertyKey,
};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use oxc_syntax::operator::AssignmentOperator;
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

    pub fn start(self) -> u32 {
        match self {
            Function::Plain(function) => function.span.start,
            Function::Arrow(arrow) => arrow.span.start,
        }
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
        PropertyKey::StringLiteral(name) => name.value.as_str().map(String::from),
        _ => None,
    }
}

/// The module that `require('source')` or `await import('source')` names.
fn required(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::CallExpression(call) => {
            let is_require = matches!(&call.callee, Expression::Identifier(callee) if callee.name == "require");
            call.arguments.first().and_then(Argument::as_expression).filter(|_| is_require).and_then(literal)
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
        Module { nodes: Nodes::of(parsed.program), parsed, file: file.to_path_buf() }
    }

    pub fn kind(&self, id: NodeId) -> AstKind<'b> {
        self.semantic.nodes().kind(id)
    }

    pub fn parent(&self, id: NodeId) -> NodeId {
        self.semantic.nodes().parent_id(id)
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
                let mut owner = member.object.get_inner_expression();
                while let Expression::StaticMemberExpression(inner) = owner {
                    owner = inner.object.get_inner_expression();
                }
                let source = match owner {
                    Expression::Identifier(owner) => self.imported(owner).map(|(source, _)| source),
                    other => required(other),
                };
                Some((source?, member.property.name.to_string()))
            }
            _ => None,
        }
    }

    /// The values assigned to a variable after its declaration, when each is assigned by a plain `=`.
    pub fn assignments(&self, symbol: SymbolId) -> Option<Vec<&'b Expression<'b>>> {
        let writes = self.semantic.scoping().get_resolved_references(symbol).filter(|each| each.is_write());
        let assigned = writes.map(|write| match self.kind(self.parent(write.node_id())) {
            AstKind::AssignmentExpression(assignment)
                if assignment.operator == AssignmentOperator::Assign
                    && matches!(assignment.left, AssignmentTarget::AssignmentTargetIdentifier(_)) =>
            {
                Some(&assignment.right)
            }
            _ => None,
        });
        assigned.collect()
    }

    /// The function that a name of the module is declared as.
    pub fn function_of(&self, symbol: SymbolId) -> Option<Function<'b>> {
        match self.declaration(symbol) {
            AstKind::Function(function) => Some(Function::Plain(function)),
            AstKind::VariableDeclarator(declarator) => Function::written(declarator.init.as_ref()?),
            _ => None,
        }
    }

    pub fn top_function(&self, name: &str) -> Option<Function<'b>> {
        let scoping = self.semantic.scoping();
        self.function_of(scoping.get_binding(scoping.root_scope_id(), name.into())?)
    }

    /// The method `name` of the class around a node.
    pub fn own_method(&self, id: NodeId, name: &str) -> Option<Function<'b>> {
        let class = self.semantic.nodes().ancestor_kinds(id).find_map(|kind| match kind {
            AstKind::Class(class) => Some(class),
            _ => None,
        })?;
        self.within(class.span()).find_map(|(_, kind)| match kind {
            AstKind::MethodDefinition(method) if key_name(&method.key).as_deref() == Some(name) => {
                Some(Function::Plain(&method.value))
            }
            AstKind::PropertyDefinition(property) if key_name(&property.key).as_deref() == Some(name) => {
                Function::written(property.value.as_ref()?)
            }
            _ => None,
        })
    }
}
