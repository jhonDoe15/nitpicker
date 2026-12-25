//! Where a value read from JSON is given a declared type.
use crate::typescript::row_fetches::find::Module;
use crate::typescript::support::nodes::Nodes;
use crate::typescript::support::words::words;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BindingPattern, CallExpression, ChainElement, Expression, Function, PropertyKey,
    TSType, TSTypeName,
};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

const MAX_DEPTH: usize = 4;

/// A JSON value and the type the code says it has.
pub struct Read<'b> {
    pub at: Span,
    pub written: &'b TSType<'b>,
    /// The outermost function around it, or the whole file.
    pub region: Span,
    /// The only members that the code goes on with.
    pub taken: Option<Vec<&'b str>>,
}

pub struct Reads<'n, 'b> {
    pub nodes: &'n Nodes<'b>,
    pub module: Module<'b, 'b>,
}

/// The called name, and what it is called on.
pub fn callee<'b>(call: &'b CallExpression<'b>) -> Option<(&'b str, Option<&'b Expression<'b>>)> {
    match call.callee.get_inner_expression() {
        Expression::Identifier(identifier) => Some((identifier.name.as_str(), None)),
        Expression::StaticMemberExpression(member) => Some((member.property.name.as_str(), Some(&member.object))),
        _ => None,
    }
}

fn is_typed(written: &TSType) -> bool {
    let named = |name: &TSTypeName| !matches!(name, TSTypeName::IdentifierReference(name) if name.name == "const");
    match written {
        TSType::TSAnyKeyword(_) | TSType::TSUnknownKeyword(_) => false,
        TSType::TSTypeReference(reference) => named(&reference.type_name),
        _ => true,
    }
}

impl<'b> Reads<'_, 'b> {
    /// `JSON.parse(...)`, where `JSON` is not a name of the file's own.
    pub fn is_json_parse(&self, call: &CallExpression) -> bool {
        matches!(callee(call), Some(("parse", Some(Expression::Identifier(owner))))
            if owner.name == "JSON" && self.nodes.symbol(owner).is_none())
    }

    /// What `.json()` is called on may be a response: not a client of its own, which may read dates itself.
    fn is_response(&self, owner: &'b Expression<'b>, depth: usize) -> bool {
        let Expression::Identifier(name) = owner.get_inner_expression() else {
            let cloned = matches!(owner.get_inner_expression(), Expression::CallExpression(call)
                if matches!(callee(call), Some(("clone" | "fetch", _))));
            let member = matches!(owner.get_inner_expression(), Expression::StaticMemberExpression(_));
            return cloned || member || matches!(owner.get_inner_expression(), Expression::AwaitExpression(_));
        };
        let Some(symbol) = self.nodes.symbol(name) else {
            return true;
        };
        let nodes = self.nodes.semantic.nodes();
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        let written = nodes
            .ancestor_kinds(declared)
            .take(2)
            .chain([nodes.kind(declared)])
            .find_map(|kind| match kind {
                AstKind::FormalParameter(parameter) => parameter.type_annotation.as_deref(),
                AstKind::VariableDeclarator(declarator) => declarator.type_annotation.as_deref(),
                _ => None,
            });
        if let Some(written) = written {
            let text = self.nodes.text(written.span);
            return ["Response", "Request", "any"].iter().any(|known| text.contains(known));
        }
        match self.nodes.initializer(name).map(Expression::get_inner_expression) {
            Some(Expression::NewExpression(made)) => {
                matches!(&made.callee, Expression::Identifier(name)
                    if name.name.ends_with("Response") || name.name.ends_with("Request"))
            }
            Some(init @ Expression::Identifier(_)) if depth < MAX_DEPTH => self.is_response(init, depth + 1),
            _ => true,
        }
    }

    /// `(response) => response.json()`.
    fn unpacks(&self, step: &'b Argument<'b>) -> bool {
        let Argument::ArrowFunctionExpression(arrow) = step else {
            return false;
        };
        matches!(arrow.get_expression().map(Expression::get_inner_expression), Some(Expression::CallExpression(call))
            if self.is_unpacked(call))
    }

    fn is_unpacked(&self, call: &'b CallExpression<'b>) -> bool {
        let owner = match callee(call) {
            Some(("json", Some(owner))) if call.arguments.is_empty() => owner,
            _ => return false,
        };
        self.is_response(owner, 0)
    }

    /// The value was just read from JSON.
    pub fn json(&self, expression: &'b Expression<'b>, depth: usize) -> bool {
        let read = |call: &'b CallExpression<'b>| match callee(call) {
            Some(("then", Some(_))) => call.arguments.len() == 1 && self.unpacks(&call.arguments[0]),
            _ if self.is_json_parse(call) => call.arguments.len() == 1,
            _ => self.is_unpacked(call),
        };
        match expression.get_inner_expression() {
            Expression::AwaitExpression(waited) => self.json(&waited.argument, depth),
            Expression::LogicalExpression(logical) => self.json(&logical.left, depth),
            Expression::Identifier(name) if depth < MAX_DEPTH => self
                .nodes
                .initializer(name)
                .is_some_and(|init| self.json(init, depth + 1)),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::CallExpression(call) => read(call),
                _ => false,
            },
            Expression::CallExpression(call) => read(call),
            _ => false,
        }
    }

    /// Every name in the type is one that the file declares or imports at its top level.
    fn is_followed(&self, written: &TSType) -> bool {
        let scoping = self.nodes.semantic.scoping();
        self.nodes
            .names(written.span())
            .all(|name| scoping.symbol_scope_id(name) == scoping.root_scope_id())
    }

    /// The names of the members that are taken from the value, when it goes nowhere as a whole.
    fn taken(&self, id: NodeId) -> Option<Vec<&'b str>> {
        match self.nodes.above(id).1 {
            AstKind::StaticMemberExpression(member) => Some(vec![member.property.name.as_str()]),
            AstKind::VariableDeclarator(declarator) => {
                let BindingPattern::ObjectPattern(pattern) = &declarator.id else {
                    return None;
                };
                let names = pattern.properties.iter().map(|property| match &property.key {
                    PropertyKey::StaticIdentifier(key) => Some(key.name.as_str()),
                    _ => None,
                });
                names.collect::<Option<Vec<_>>>().filter(|_| pattern.rest.is_none())
            }
            _ => None,
        }
    }

    fn region(&self, id: NodeId) -> Span {
        let kinds = self.nodes.semantic.nodes().ancestor_kinds(id);
        let inside = kinds.take_while(|kind| !matches!(kind, AstKind::Class(_)));
        let functions =
            inside.filter(|kind| matches!(kind, AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)));
        functions.last().map_or(self.module.program.span, |kind| kind.span())
    }

    /// The type that the function around a node says it returns.
    fn returned(&self, id: NodeId) -> Option<&'b TSType<'b>> {
        self.nodes
            .semantic
            .nodes()
            .ancestor_kinds(id)
            .find_map(|kind| match kind {
                AstKind::Function(Function { return_type, .. }) => Some(return_type.as_deref()),
                AstKind::ArrowFunctionExpression(ArrowFunctionExpression { return_type, .. }) => {
                    Some(return_type.as_deref())
                }
                _ => None,
            })?
            .map(|annotation| &annotation.type_annotation)
    }

    fn read(&self, id: NodeId, kind: AstKind<'b>) -> Option<Read<'b>> {
        let (at, value, written) = match kind {
            AstKind::TSAsExpression(cast) => (cast.span, &cast.expression, &cast.type_annotation),
            AstKind::TSTypeAssertion(cast) => (cast.span, &cast.expression, &cast.type_annotation),
            AstKind::VariableDeclarator(declarator) => {
                let written = &declarator.type_annotation.as_ref()?.type_annotation;
                (declarator.span, declarator.init.as_ref()?, written)
            }
            AstKind::ReturnStatement(found) => (found.span, found.argument.as_ref()?, self.returned(id)?),
            AstKind::ArrowFunctionExpression(arrow) => {
                let written = &arrow.return_type.as_ref()?.type_annotation;
                (arrow.span, arrow.get_expression()?, written)
            }
            _ => return None,
        };
        let cast = matches!(kind, AstKind::TSAsExpression(_) | AstKind::TSTypeAssertion(_));
        let found =
            (cast || !self.is_cast(value, 0)) && is_typed(written) && self.json(value, 0) && self.is_followed(written);
        let taken = if cast { self.taken(id) } else { None };
        found.then(|| Read {
            at: value.span().merge(at),
            written,
            region: self.region(id),
            taken,
        })
    }

    /// The value got its type before, where it is reported.
    fn is_cast(&self, value: &'b Expression<'b>, depth: usize) -> bool {
        match value.without_parentheses() {
            Expression::TSAsExpression(cast) => is_typed(&cast.type_annotation),
            Expression::TSTypeAssertion(cast) => is_typed(&cast.type_annotation),
            Expression::LogicalExpression(either) => self.is_cast(&either.left, depth),
            Expression::Identifier(name) if depth < MAX_DEPTH => {
                let declared = self.nodes.symbol(name).and_then(|symbol| self.nodes.declarator(symbol));
                declared.is_some_and(|declared| {
                    declared.type_annotation.is_some()
                        || declared.init.as_ref().is_some_and(|init| self.is_cast(init, depth + 1))
                })
            }
            _ => false,
        }
    }

    pub fn all(&self) -> Vec<Read<'b>> {
        self.nodes
            .within(self.module.program.span)
            .filter_map(|(id, kind)| self.read(id, kind))
            .collect()
    }

    /// Every call in a piece of code, by the words of its name.
    pub fn calls(&self, region: Span) -> impl Iterator<Item = (&'b CallExpression<'b>, Vec<String>)> + '_ {
        self.nodes.within(region).filter_map(|(_, kind)| match kind {
            AstKind::CallExpression(call) if !self.is_json_parse(call) => {
                callee(call).map(|(name, _)| (call, words(name)))
            }
            _ => None,
        })
    }
}

pub fn argument_text<'b>(module: Module<'b, 'b>, arguments: &[Argument<'b>]) -> Vec<&'b str> {
    arguments
        .iter()
        .map(|argument| argument.span().source_text(module.text))
        .collect()
}
