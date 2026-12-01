//! Files oxc reads without error that ESLint's scope manager binds differently, so a rule would answer from other
//! variables than ESLint: a block-level function named outside its block (Annex B), and a value named only by a type
//! alias and a namespace that holds no values.
use oxc_ast::AstKind;
use oxc_semantic::{Semantic, SymbolFlags};

pub fn differs(semantic: &Semantic) -> bool {
    hoisted_block_function_used_outside(semantic) || value_named_by_types_only(semantic)
}

/// oxc binds a sloppy-mode function declared in a block also in the enclosing function (Annex B.3.3), and resolves
/// uses after the block to it. ESLint's scope manager keeps the function in its block, so such a use is a global.
fn hoisted_block_function_used_outside(semantic: &Semantic) -> bool {
    let scoping = semantic.scoping();
    scoping.symbol_ids().any(|symbol| {
        let node = semantic.nodes().get_node(scoping.symbol_declaration(symbol));
        let block_function = matches!(node.kind(), AstKind::Function(function) if function.is_declaration() && function.body.is_some());
        let block = node.scope_id();
        if !block_function || block == scoping.symbol_scope_id(symbol) {
            return false;
        }
        scoping.get_resolved_references(symbol).any(|reference| {
            let used = semantic.nodes().get_node(reference.node_id()).scope_id();
            !scoping.scope_ancestors(used).any(|scope| scope == block)
        })
    })
}

/// A name declared by a type alias and a namespace without values has no value binding in oxc, so a value use of it
/// stays unresolved; ESLint's scope manager resolves it to the one variable the two declarations make.
fn value_named_by_types_only(semantic: &Semantic) -> bool {
    let scoping = semantic.scoping();
    semantic.nodes().iter().any(|node| {
        let AstKind::IdentifierReference(identifier) = node.kind() else { return false };
        let reference = scoping.get_reference(identifier.reference_id());
        if reference.symbol_id().is_some() || reference.flags().is_type() {
            return false;
        }
        scoping.scope_ancestors(node.scope_id()).find_map(|scope| scoping.get_binding(scope, identifier.name)).is_some_and(|symbol| {
            let flags = scoping.symbol_flags(symbol);
            flags.contains(SymbolFlags::NamespaceModule) && flags.intersects(SymbolFlags::TypeAlias) && !flags.intersects(SymbolFlags::Value)
        })
    })
}
