//! Which input a piece of code reads, and what an input is made from.
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{
    BindingPattern, ChainElement, ComputedMemberExpression, Expression, IdentifierReference, StaticMemberExpression,
};
use oxc_semantic::SymbolId;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

/// A variable and the members read from it, such as the parts of `query.from`.
pub type Path = Vec<Part>;

#[derive(Clone, PartialEq, Eq)]
pub enum Part {
    Variable(SymbolId),
    Name(String),
}

pub fn named(part: &Part, name: &str) -> bool {
    matches!(part, Part::Name(written) if written == name)
}

const ALIASES: usize = 8;

#[derive(Clone, Copy)]
pub struct Inputs<'a, 'b> {
    pub nodes: &'a Nodes<'b>,
}

impl<'b> Inputs<'_, 'b> {
    pub fn path(&self, expression: &Expression<'b>) -> Option<Path> {
        self.followed(expression, ALIASES)
    }

    fn followed(&self, expression: &Expression<'b>, left: usize) -> Option<Path> {
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => Some(self.variable(identifier, left)),
            Expression::ThisExpression(_) => Some(vec![Part::Name("this".to_string())]),
            Expression::StaticMemberExpression(member) => self.member(member, left),
            Expression::ComputedMemberExpression(member) => self.keyed(member, left),
            Expression::ChainExpression(chain) => match &chain.expression {
                ChainElement::StaticMemberExpression(member) => self.member(member, left),
                ChainElement::ComputedMemberExpression(member) => self.keyed(member, left),
                ChainElement::TSNonNullExpression(cast) => self.followed(&cast.expression, left),
                _ => None,
            },
            _ => None,
        }
    }

    fn member(&self, member: &StaticMemberExpression<'b>, left: usize) -> Option<Path> {
        let mut path = self.followed(&member.object, left)?;
        path.push(Part::Name(member.property.name.to_string()));
        Some(path)
    }

    /// A member that is read by a written text.
    fn keyed(&self, member: &ComputedMemberExpression<'b>, left: usize) -> Option<Path> {
        let Expression::StringLiteral(name) = &member.expression else {
            return None;
        };
        let mut path = self.followed(&member.object, left)?;
        path.push(Part::Name(name.value.as_str()?.to_string()));
        Some(path)
    }

    /// A constant that only names a member of something else stands for that member.
    fn variable(&self, identifier: &IdentifierReference<'b>, left: usize) -> Path {
        let Some(symbol) = self.nodes.symbol(identifier) else {
            return vec![Part::Name(identifier.name.to_string())];
        };
        self.alias(symbol, left).unwrap_or_else(|| vec![Part::Variable(symbol)])
    }

    fn alias(&self, symbol: SymbolId, left: usize) -> Option<Path> {
        if left == 0 || self.nodes.semantic.scoping().symbol_is_mutated(symbol) {
            return None;
        }
        let declarator = self.nodes.declarator(symbol)?;
        let init = declarator.init.as_ref()?;
        match &declarator.id {
            BindingPattern::BindingIdentifier(_) => self.followed(init, left - 1),
            BindingPattern::ObjectPattern(pattern) => {
                let property = pattern.properties.iter().find(|property| {
                    let id = property.value.get_binding_identifier();
                    id.is_some_and(|id| id.symbol_id.get() == Some(symbol))
                })?;
                if matches!(property.value, BindingPattern::AssignmentPattern(_)) {
                    return None;
                }
                let mut path = self.followed(init, left - 1)?;
                path.push(Part::Name(property.key.static_name()?.as_str()?.to_string()));
                Some(path)
            }
            _ => None,
        }
    }

    /// The inputs a piece of code reads, and the variables that they are made from.
    fn reads(&self, region: Span, seen: &mut HashSet<SymbolId>, found: &mut Vec<Path>) {
        for (_, kind) in self.nodes.within(region) {
            match kind {
                AstKind::IdentifierReference(identifier) => {
                    found.push(self.variable(identifier, ALIASES));
                    if let Some(symbol) = self.nodes.symbol(identifier).filter(|symbol| seen.insert(*symbol)) {
                        self.sources(symbol, seen, found);
                    }
                }
                AstKind::StaticMemberExpression(member) => found.extend(self.member(member, ALIASES)),
                AstKind::ComputedMemberExpression(member) => found.extend(self.keyed(member, ALIASES)),
                _ => {}
            }
        }
    }

    /// What a variable is made from: what it starts as, what it is set to, and the conditions of setting it.
    fn sources(&self, symbol: SymbolId, seen: &mut HashSet<SymbolId>, found: &mut Vec<Path>) {
        if let Some(declarator) = self.nodes.declarator(symbol) {
            if let Some(init) = &declarator.init {
                self.reads(init.span(), seen, found);
            }
            if !matches!(declarator.id, BindingPattern::BindingIdentifier(_)) {
                self.reads(declarator.id.span(), seen, found);
            }
        }
        if !self.nodes.semantic.scoping().symbol_is_mutated(symbol) {
            return;
        }
        let nodes = self.nodes.semantic.nodes();
        let references = self.nodes.semantic.scoping().get_resolved_references(symbol);
        for reference in references.filter(|reference| reference.is_write()) {
            for above in nodes.ancestor_ids(reference.node_id()) {
                match nodes.kind(above) {
                    AstKind::AssignmentExpression(assignment) => self.reads(assignment.right.span(), seen, found),
                    AstKind::IfStatement(branch) => self.decides(symbol, branch.test.span(), seen, found),
                    AstKind::ConditionalExpression(choice) => self.decides(symbol, choice.test.span(), seen, found),
                    AstKind::Function(_) | AstKind::ArrowFunctionExpression(_) => break,
                    _ => {}
                }
            }
        }
    }

    /// The inputs a piece of code names, without what they are made from.
    pub fn named_in(&self, region: Span) -> Vec<Path> {
        let paths = self.nodes.within(region).filter_map(|(_, kind)| match kind {
            AstKind::IdentifierReference(identifier) => Some(self.variable(identifier, ALIASES)),
            AstKind::StaticMemberExpression(member) => self.member(member, ALIASES),
            AstKind::ComputedMemberExpression(member) => self.keyed(member, ALIASES),
            _ => None,
        });
        paths.collect()
    }

    /// A condition that reads the variable itself only gives it a default, which makes it from nothing.
    fn decides(&self, symbol: SymbolId, test: Span, seen: &mut HashSet<SymbolId>, found: &mut Vec<Path>) {
        if !self.nodes.names(test).any(|named| named == symbol) {
            self.reads(test, seen, found);
        }
    }

    pub fn uses(&self, region: Span, input: &[Part]) -> bool {
        let mut found = Vec::new();
        self.reads(region, &mut HashSet::new(), &mut found);
        found.iter().any(|path| path.starts_with(input))
    }

    /// The first input is the second one, a part of it, or computed from it.
    pub fn made_from(&self, input: &[Part], other: &[Part]) -> bool {
        if input.starts_with(other) {
            return true;
        }
        let Some(Part::Variable(symbol)) = input.first() else {
            return false;
        };
        let declared = self.nodes.declaration(*symbol);
        if declared.is_function_like() {
            return false;
        }
        let mut found = Vec::new();
        self.sources(*symbol, &mut HashSet::from([*symbol]), &mut found);
        found.iter().any(|path| path.starts_with(other))
    }
}
