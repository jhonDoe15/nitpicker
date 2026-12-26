//! The variables of a declaration that hold what the caller passed in.
use super::{Code, called};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, ForStatementLeft, FormalParameters};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

pub struct Given {
    /// Where a variable that the caller controls is read.
    reads: Vec<u32>,
}

fn bound(pattern: &BindingPattern) -> Vec<SymbolId> {
    pattern
        .get_binding_identifiers()
        .iter()
        .filter_map(|id| id.symbol_id.get())
        .collect()
}

fn parameters(params: &FormalParameters) -> Vec<SymbolId> {
    let rest = params.rest.iter().flat_map(|rest| bound(&rest.rest.argument));
    params
        .items
        .iter()
        .flat_map(|each| bound(&each.pattern))
        .chain(rest)
        .collect()
}

/// Stores a new record, so what it gives back is not one that the caller named.
fn creates(nodes: &[(NodeId, AstKind)], span: Span) -> bool {
    let from = nodes.partition_point(|(_, kind)| kind.span().start < span.start);
    let mut inside = nodes[from..]
        .iter()
        .take_while(|(_, kind)| kind.span().start < span.end);
    inside.any(|(_, kind)| {
        matches!(kind, AstKind::CallExpression(call)
            if called(&call.callee).is_some_and(|name| super::writes::CREATES.contains(&name)))
    })
}

/// Variables, and the code whose value they take.
fn flows(code: &Code, nodes: &[(NodeId, AstKind)]) -> Vec<(Vec<SymbolId>, Span)> {
    let mut found = Vec::new();
    for (id, kind) in nodes {
        match kind {
            AstKind::VariableDeclarator(declarator) => {
                let init = declarator
                    .init
                    .as_ref()
                    .map(GetSpan::span)
                    .filter(|span| !creates(nodes, *span));
                found.extend(init.map(|span| (bound(&declarator.id), span)));
            }
            AstKind::ForOfStatement(each) => {
                if let ForStatementLeft::VariableDeclaration(declared) = &each.left {
                    let names = declared.declarations.iter().flat_map(|each| bound(&each.id)).collect();
                    found.push((names, each.right.span()));
                }
            }
            AstKind::ArrowFunctionExpression(arrow) => {
                found.extend(receiver(code, *id).map(|span| (parameters(&arrow.params), span)));
            }
            AstKind::Function(function) => {
                found.extend(receiver(code, *id).map(|span| (parameters(&function.params), span)));
            }
            _ => {}
        }
    }
    found
}

/// The list in `ids.map((id) => ...)`.
fn receiver(code: &Code, function: NodeId) -> Option<Span> {
    let AstKind::CallExpression(call) = code.above(function) else {
        return None;
    };
    match call.callee.get_inner_expression() {
        Expression::StaticMemberExpression(member) => Some(member.object.span()),
        _ => None,
    }
}

/// The parameters of the declaration's own function, or of the functions it hands to a wrapper.
fn own(nodes: &[(NodeId, AstKind)]) -> Vec<SymbolId> {
    let functions: Vec<(Span, &FormalParameters)> = nodes
        .iter()
        .filter_map(|(_, kind)| match kind {
            AstKind::Function(function) => Some((function.span, &*function.params)),
            AstKind::ArrowFunctionExpression(arrow) => Some((arrow.span, &*arrow.params)),
            _ => None,
        })
        .collect();
    let outer = functions.iter().filter(|(span, _)| {
        !functions
            .iter()
            .any(|(other, _)| other != span && other.contains_inclusive(*span))
    });
    outer.flat_map(|(_, params)| parameters(params)).collect()
}

impl Given {
    pub fn of(code: &Code, nodes: &[(NodeId, AstKind)]) -> Given {
        let named: Vec<(u32, SymbolId)> = nodes
            .iter()
            .filter_map(|(_, kind)| match kind {
                AstKind::IdentifierReference(name) => Some((name.span.start, code.symbol(name)?)),
                _ => None,
            })
            .collect();
        let mut held: HashSet<SymbolId> = own(nodes).into_iter().collect();
        let flows = flows(code, nodes);
        loop {
            let before = held.len();
            for (names, span) in &flows {
                let from = named.partition_point(|(start, _)| *start < span.start);
                let inside = named[from..].iter().take_while(|(start, _)| *start < span.end);
                if inside.into_iter().any(|(_, symbol)| held.contains(symbol)) {
                    held.extend(names);
                }
            }
            if held.len() == before {
                break;
            }
        }
        Given {
            reads: named
                .into_iter()
                .filter(|(_, name)| held.contains(name))
                .map(|(start, _)| start)
                .collect(),
        }
    }

    pub fn is_in(&self, span: Span) -> bool {
        let from = self.reads.partition_point(|start| *start < span.start);
        self.reads.get(from).is_some_and(|start| *start < span.end)
    }
}
