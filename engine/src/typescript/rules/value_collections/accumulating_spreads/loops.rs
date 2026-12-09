//! `loop-spread-sites.mts`: the assignments in a loop that spread a `let` variable into its own next value.
use super::messages::Kind;
use super::shapes::LOOPS;
use crate::typescript::rules::Context;
use crate::typescript::strings::is_space;
use crate::typescript::rules::signatures::unwrap;
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const WRAPPERS: &[&str] =
    &["TSAsExpression", "TSSatisfiesExpression", "TSTypeAssertion", "TSNonNullExpression", "TSInstantiationExpression"];

/// `innerExpression`: the value under type assertions, `!` and instantiations.
pub fn inner(node: Node) -> Node {
    unwrap(node, WRAPPERS)
}

fn is_blank(character: char) -> bool {
    is_space(character) || matches!(character, '\u{85}' | '\u{200B}')
}

/// Whether the token before the identifier is `(`, skipping what the TypeScript scanner skips.
pub fn parenthesized(context: &Context, identifier: Node) -> bool {
    let text = context.file.text;
    let comments = &context.file.program.comments;
    let mut at = identifier.start() as usize;
    loop {
        at = text[..at].trim_end_matches(is_blank).len();
        match comments.iter().find(|comment| comment.span.end as usize == at) {
            Some(comment) => at = comment.span.start as usize,
            None => break,
        }
    }
    text[..at].ends_with('(')
}

/// typescript-eslint writes no target behind `satisfies` or behind two wrappers.
fn counted_write(identifier: Node) -> bool {
    let mut outer = identifier;
    let (mut wrappers, mut satisfies) = (0, false);
    while let Some(parent) = outer.parent().filter(|parent| parent.node("expression") == Some(outer)) {
        match parent.kind() {
            "TSSatisfiesExpression" => satisfies = true,
            "TSAsExpression" | "TSNonNullExpression" | "TSTypeAssertion" => {}
            _ => break,
        }
        wrappers += 1;
        outer = parent;
    }
    let target = outer.parent().is_some_and(|parent| {
        parent.is("UpdateExpression") || (parent.is("AssignmentExpression") && parent.node("left") == Some(outer))
    });
    !(target && (satisfies || wrappers > 1))
}

fn self_spreads<'v>(context: &Context, scopes: &Scopes<'_, 'v>, symbol: SymbolId) -> Vec<Node<'v>> {
    scopes
        .references(symbol)
        .into_iter()
        .filter_map(|reference| {
            let identifier = reference.identifier;
            let spread = identifier.parent().filter(|spread| spread.is("SpreadElement") && spread.node("argument") == Some(identifier))?;
            (!parenthesized(context, identifier)).then_some(spread)
        })
        .collect()
}

fn contains(outer: Node, inner: Node) -> bool {
    outer.start() <= inner.start() && inner.end() <= outer.end()
}

fn site_of<'v>(identifier: Node<'v>, declaration: Node, spreads: &[Node<'v>]) -> Option<(Node<'v>, Kind)> {
    let assignment = identifier.parent().filter(|assignment| {
        assignment.is("AssignmentExpression") && assignment.text("operator").as_deref() == Some("=") && assignment.node("left") == Some(identifier)
    })?;
    let value = inner(assignment.node("right")?);
    let kind = match value.kind() {
        "ArrayExpression" => Kind::LoopArray,
        "ObjectExpression" => Kind::LoopObject,
        _ => return None,
    };
    let spread = spreads.iter().copied().find(|candidate| contains(value, *candidate))?;
    let in_loop = assignment.ancestors().any(|node| LOOPS.contains(&node.kind()) && !contains(node, declaration));
    in_loop.then_some((spread, kind))
}

/// `loopSites`: every write of the variable must be such a site, or there are none.
pub fn loop_sites<'v>(context: &Context, scopes: &Scopes<'_, 'v>, symbol: SymbolId, declaration: Node<'v>) -> Option<Vec<(Node<'v>, Kind)>> {
    let spreads = self_spreads(context, scopes, symbol);
    let declared: Vec<u32> = scopes.defs(symbol).iter().filter(|definition| definition.kind == DefKind::Variable).map(|definition| definition.name.start()).collect();
    let mut sites = Vec::new();
    for reference in scopes.references(symbol) {
        if !reference.write || !counted_write(reference.identifier) || declared.contains(&reference.identifier.start()) {
            continue;
        }
        sites.push(site_of(reference.identifier, declaration, &spreads)?);
    }
    Some(sites)
}
