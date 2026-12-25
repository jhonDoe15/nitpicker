//! Whether a number is read from a `Content-Length` header: the code that makes it names the header, or runs only for
//! it.
use super::super::sources::Sources;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};
use std::collections::HashSet;

fn says(sources: &Sources, span: Span) -> bool {
    sources.nodes.text(span).to_ascii_lowercase().contains("content-length")
}

/// Whether the expression, or what a name in it is set to, names the header.
fn mentions<'b>(sources: &Sources<'b>, expression: &'b Expression<'b>, seen: &mut HashSet<Span>) -> bool {
    if !seen.insert(expression.span()) {
        return false;
    }
    says(sources, expression.span())
        || sources.nodes.within(expression.span()).any(|(_, kind)| {
            let AstKind::IdentifierReference(name) = kind else {
                return false;
            };
            let Some(symbol) = sources.nodes.symbol(name) else {
                return false;
            };
            let declared = sources
                .nodes
                .declarator(symbol)
                .and_then(|declarator| declarator.init.as_ref());
            declared.is_some_and(|value| mentions(sources, value, seen))
        })
}

/// An `if` or a `case` around the node that names the header.
fn guarded(sources: &Sources, id: NodeId) -> bool {
    let nodes = sources.nodes.semantic.nodes();
    let inner = nodes.kind(id).span();
    nodes.ancestor_ids(id).any(|above| match nodes.kind(above) {
        AstKind::IfStatement(branch) => {
            branch.consequent.span().contains_inclusive(inner) && says(sources, branch.test.span())
        }
        AstKind::SwitchCase(case) => case.test.as_ref().is_some_and(|test| says(sources, test.span())),
        _ => false,
    })
}

pub fn from_header<'b>(sources: &Sources<'b>, id: NodeId, read: &'b Expression<'b>) -> bool {
    mentions(sources, read, &mut HashSet::new()) || guarded(sources, id)
}
