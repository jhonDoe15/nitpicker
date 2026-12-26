//! The nodes the browser never runs: in a server branch, or in a function that only such a branch calls.
use super::super::module::Module;
use super::only_on_server;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;
use std::collections::HashSet;

/// A callback that only the server renders with.
fn is_server_callback(module: &Module, id: NodeId) -> bool {
    matches!(
        module.semantic.nodes().kind(id),
        AstKind::ArrowFunctionExpression(_) | AstKind::Function(_)
    ) && matches!(module.above(id).1, AstKind::CallExpression(call)
            if matches!(&call.callee, Expression::Identifier(name) if name.name == "useServerInsertedHTML"))
}

/// The local name of a function that no other module can reach.
fn local_name(module: &Module, function: NodeId) -> Option<SymbolId> {
    let (declared, symbol) = match module.semantic.nodes().kind(function) {
        AstKind::Function(found) if found.is_declaration() => (function, found.id.as_ref()?.symbol_id.get()?),
        _ => match module.above(function) {
            (above, AstKind::VariableDeclarator(declarator)) => (
                module.above(above).0,
                declarator.id.get_binding_identifier()?.symbol_id.get()?,
            ),
            _ => return None,
        },
    };
    let exported = matches!(
        module.above(declared).1,
        AstKind::ExportDeclaration(_) | AstKind::ExportDefaultDeclaration(_)
    );
    (!exported).then_some(symbol)
}

fn is_skipped(module: &Module, id: NodeId, seen: &mut HashSet<SymbolId>) -> bool {
    let nodes = module.semantic.nodes();
    let span = nodes.kind(id).span();
    if nodes
        .ancestors(id)
        .any(|above| only_on_server(module, above.kind(), span))
    {
        return true;
    }
    nodes.ancestor_ids(id).any(|above| {
        if is_server_callback(module, above) {
            return true;
        }
        let Some(symbol) = local_name(module, above).filter(|symbol| seen.insert(*symbol)) else {
            return false;
        };
        let known = module.skipped.borrow().get(&symbol).copied();
        let skipped = known.unwrap_or_else(|| {
            let uses: Vec<NodeId> = module.uses(symbol).collect();
            !uses.is_empty() && uses.into_iter().all(|each| is_skipped(module, each, seen))
        });
        module.skipped.borrow_mut().insert(symbol, skipped);
        seen.remove(&symbol);
        skipped
    })
}

/// The node is in code that the browser never runs.
pub fn is_server_only(module: &Module, id: NodeId) -> bool {
    is_skipped(module, id, &mut HashSet::new())
}
