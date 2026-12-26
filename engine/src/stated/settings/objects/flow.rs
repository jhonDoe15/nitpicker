use super::index;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    Argument, AssignmentTarget, BindingPattern, CallExpression, Expression, IdentifierReference, PropertyKey,
};
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::{BTreeSet, HashSet};

pub const DEFAULT: &str = "default";

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Passed {
    pub callee: String,
    pub at: usize,
    pub property: Option<String>,
    pub source: Option<String>,
}

pub struct Flow<'s, 'a> {
    pub semantic: &'s Semantic<'a>,
    pub wrapped: bool,
    pub names: BTreeSet<String>,
    pub handed_on: bool,
    pub passed: BTreeSet<Passed>,
    followed: HashSet<SymbolId>,
}

fn is_wrapper(kind: AstKind) -> bool {
    matches!(
        kind,
        AstKind::ParenthesizedExpression(_)
            | AstKind::TSAsExpression(_)
            | AstKind::TSSatisfiesExpression(_)
            | AstKind::TSNonNullExpression(_)
            | AstKind::TSTypeAssertion(_)
            | AstKind::ChainExpression(_)
            | AstKind::AwaitExpression(_)
            | AstKind::SpreadElement(_)
    )
}

impl<'s, 'a> Flow<'s, 'a> {
    pub fn new(semantic: &'s Semantic<'a>) -> Flow<'s, 'a> {
        Flow {
            semantic,
            wrapped: false,
            names: BTreeSet::new(),
            handed_on: false,
            passed: BTreeSet::new(),
            followed: HashSet::new(),
        }
    }

    pub fn symbol(&mut self, symbol: SymbolId) {
        if !self.followed.insert(symbol) {
            return;
        }
        let references: Vec<NodeId> = self
            .semantic
            .scoping()
            .get_resolved_references(symbol)
            .map(oxc_semantic::Reference::node_id)
            .collect();
        for reference in references {
            self.value(reference);
        }
    }

    fn is_exported(&self, node: NodeId) -> bool {
        let nodes = self.semantic.nodes();
        let above = nodes.parent_id(node);
        matches!(nodes.kind(nodes.parent_id(above)), AstKind::ExportDeclaration(_))
    }

    fn bound(&mut self, node: NodeId, pattern: &BindingPattern<'a>) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => {
                if self.is_exported(node) {
                    self.names.insert(id.name.to_string());
                }
                self.symbol(id.symbol_id());
            }
            BindingPattern::ObjectPattern(object) if object.rest.is_none() && !self.is_exported(node) => {
                if self.wrapped {
                    self.handed_on = true;
                }
            }
            _ => self.handed_on = true,
        }
    }

    pub fn loaded(&mut self, import: NodeId, names: &BTreeSet<String>) {
        let nodes = self.semantic.nodes();
        let mut parent = nodes.parent_id(import);
        while is_wrapper(nodes.kind(parent)) {
            parent = nodes.parent_id(parent);
        }
        if let AstKind::StaticMemberExpression(member) = nodes.kind(parent) {
            self.handed_on |= member.property.name == "then";
            if names.contains(member.property.name.as_str()) {
                self.value(parent);
            }
            return;
        }
        let AstKind::VariableDeclarator(declarator) = nodes.kind(parent) else {
            self.handed_on |= !matches!(nodes.kind(parent), AstKind::ExpressionStatement(_));
            return;
        };
        let BindingPattern::ObjectPattern(object) = &declarator.id else {
            self.handed_on = true;
            return;
        };
        self.handed_on |= object.rest.is_some();
        for property in &object.properties {
            let named = matches!(&property.key, PropertyKey::StaticIdentifier(id) if names.contains(id.name.as_str()));
            if named {
                self.bound(parent, &property.value);
            }
        }
    }

    fn returned(&mut self, node: NodeId) {
        let nodes = self.semantic.nodes();
        let function = nodes.ancestor_ids(node).find(|above| {
            matches!(
                nodes.kind(*above),
                AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
            )
        });
        let Some(function) = function else { return };
        match nodes.kind(function) {
            AstKind::Function(it) if it.is_declaration() => {
                let Some(id) = &it.id else {
                    self.handed_on = true;
                    return;
                };
                match nodes.parent_kind(function) {
                    AstKind::ExportDeclaration(_) => {
                        self.names.insert(id.name.to_string());
                    }
                    AstKind::ExportDefaultDeclaration(_) => {
                        self.names.insert(DEFAULT.to_string());
                    }
                    _ => {}
                }
                self.symbol(id.symbol_id());
            }
            _ => self.value(function),
        }
    }

    fn declaration(&self, id: &IdentifierReference<'a>) -> Option<NodeId> {
        let scoping = self.semantic.scoping();
        let symbol = scoping.get_reference(id.reference_id.get()?).symbol_id()?;
        Some(scoping.symbol_declaration(symbol))
    }

    fn source_of(&self, id: &IdentifierReference<'a>) -> Option<String> {
        let nodes = self.semantic.nodes();
        nodes.ancestor_kinds(self.declaration(id)?).find_map(|kind| match kind {
            AstKind::ImportDeclaration(import) => import.source.value.as_str().map(str::to_string),
            _ => None,
        })
    }

    fn then(&mut self, call: &CallExpression<'a>) {
        match call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .map(Expression::get_inner_expression)
        {
            Some(Expression::ArrowFunctionExpression(then)) if !then.params.items.is_empty() => {
                self.pattern(&then.params.items[0].pattern);
            }
            _ => self.handed_on = true,
        }
    }

    fn argument(&mut self, call: &CallExpression<'a>, argument: Span, property: Option<String>) {
        let at = call.arguments.iter().position(|given| given.span() == argument);
        match (call.callee.get_inner_expression(), at) {
            (Expression::Identifier(id), Some(at)) => {
                let source = self.source_of(id);
                self.passed.insert(Passed {
                    callee: id.name.to_string(),
                    at,
                    property,
                    source,
                });
            }
            _ => self.handed_on = true,
        }
    }

    fn held(&mut self, node: NodeId, name: Option<String>) {
        let nodes = self.semantic.nodes();
        let mut child = nodes.parent_id(node);
        let is_cast = |kind| is_wrapper(kind) && !matches!(kind, AstKind::SpreadElement(_));
        while is_cast(nodes.parent_kind(child)) {
            child = nodes.parent_id(child);
        }
        match (nodes.parent_kind(child), name) {
            (AstKind::CallExpression(call), Some(name)) => self.argument(call, nodes.kind(child).span(), Some(name)),
            _ => self.handed_on = true,
        }
    }

    pub fn member(&mut self, symbol: SymbolId, property: &str) {
        let nodes = self.semantic.nodes();
        for reference in self.semantic.scoping().get_resolved_references(symbol) {
            let node = reference.node_id();
            match nodes.parent_kind(node) {
                AstKind::StaticMemberExpression(member) if member.property.name == property => {
                    self.value(nodes.parent_id(node));
                }
                AstKind::StaticMemberExpression(_) | AstKind::TSTypeQuery(_) | AstKind::TSQualifiedName(_) => {}
                _ => self.handed_on = true,
            }
        }
    }

    pub fn pattern(&mut self, pattern: &BindingPattern<'a>) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => self.symbol(id.symbol_id()),
            BindingPattern::ObjectPattern(object) => self.handed_on |= object.rest.is_some(),
            BindingPattern::AssignmentPattern(assigned) => self.pattern(&assigned.left),
            BindingPattern::ArrayPattern(_) => self.handed_on = true,
        }
    }

    fn assigned(&mut self, target: &AssignmentTarget<'a>) {
        let symbol = match target {
            AssignmentTarget::AssignmentTargetIdentifier(id) => id
                .reference_id
                .get()
                .and_then(|id| self.semantic.scoping().get_reference(id).symbol_id()),
            _ => None,
        };
        match symbol {
            Some(symbol) => self.symbol(symbol),
            None => self.handed_on = true,
        }
    }

    pub fn value(&mut self, node: NodeId) {
        let nodes = self.semantic.nodes();
        let (mut child, mut parent) = (node, nodes.parent_id(node));
        while is_wrapper(nodes.kind(parent)) {
            (child, parent) = (parent, nodes.parent_id(parent));
        }
        let span: Span = nodes.kind(child).span();
        match nodes.kind(parent) {
            AstKind::StaticMemberExpression(member) if member.object.span() == span => {
                let name = member.property.name.as_str();
                if let ("then", AstKind::CallExpression(call)) = (name, nodes.parent_kind(parent)) {
                    self.then(call);
                } else if self.wrapped && member.property.name == "data" {
                    self.wrapped = false;
                    self.value(parent);
                    self.wrapped = true;
                }
            }
            AstKind::ComputedMemberExpression(member) if member.object.span() == span => {
                self.handed_on |= !index::is_written_out(self.semantic, &member.expression);
            }
            AstKind::CallExpression(call) if call.callee.span() == span => self.value(parent),
            AstKind::CallExpression(call) => self.argument(call, span, None),
            AstKind::ObjectProperty(property) => {
                self.held(
                    parent,
                    property
                        .key
                        .static_name()
                        .and_then(|name| name.as_str().map(str::to_string)),
                );
            }
            AstKind::AssignmentExpression(assignment) => {
                if assignment.left.span() != span {
                    self.assigned(&assignment.left);
                }
            }
            AstKind::FormalParameter(parameter) => self.pattern(&parameter.pattern),
            AstKind::ReturnStatement(_) | AstKind::ArrowFunctionExpression(_) => self.returned(child),
            AstKind::ConditionalExpression(choice) => {
                if choice.test.span() != span {
                    self.value(parent);
                }
            }
            AstKind::LogicalExpression(_) | AstKind::ObjectExpression(_) => self.value(parent),
            AstKind::VariableDeclarator(declarator) => self.bound(parent, &declarator.id),
            AstKind::ExportDefaultDeclaration(_) => {
                self.names.insert(DEFAULT.to_string());
            }
            AstKind::ExportSpecifier(specifier) => {
                self.names.insert(specifier.exported.name().to_string());
            }
            AstKind::ExpressionStatement(_)
            | AstKind::BinaryExpression(_)
            | AstKind::ComputedMemberExpression(_)
            | AstKind::IfStatement(_)
            | AstKind::UnaryExpression(_)
            | AstKind::TSTypeQuery(_)
            | AstKind::TSQualifiedName(_) => {}
            _ => self.handed_on = true,
        }
    }
}
