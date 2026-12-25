//! Files oxc reads without error that ESLint's scope manager binds differently, so a rule would answer from other
//! variables than ESLint: a block-level function named outside its block (Annex B), a value named only by types and
//! a namespace that holds no values, a class declaration whose name is written, a class decorator written before
//! `export` that names a type parameter of the class, and an enum member named by a string and used by name.
use oxc_ast::AstKind;
use oxc_ast::ast::TSEnumMemberName;
use oxc_semantic::{Semantic, SymbolFlags};
use oxc_span::GetSpan;

pub fn differs(semantic: &Semantic) -> bool {
    hoisted_block_function_used_outside(semantic)
        || value_named_by_types_only(semantic)
        || written_class_name(semantic)
        || decorator_names_type_parameter(semantic)
        || string_enum_member_used_by_name(semantic)
}

/// Whether an identifier reference named one of `names` lies inside the span.
fn names_used_within(semantic: &Semantic, span: oxc_span::Span, names: &[&str]) -> bool {
    semantic.nodes().iter().any(|node| {
        let AstKind::IdentifierReference(identifier) = node.kind() else {
            return false;
        };
        span.start <= identifier.span.start
            && identifier.span.end <= span.end
            && names.contains(&identifier.name.as_str())
    })
}

/// ESLint's scope manager makes two variables of a class declaration's name, one outside and one inside the class,
/// where oxc has one symbol: a write to the name reaches both for oxc and only one for ESLint.
fn written_class_name(semantic: &Semantic) -> bool {
    let scoping = semantic.scoping();
    semantic.nodes().iter().any(|node| {
        let AstKind::Class(class) = node.kind() else {
            return false;
        };
        let Some(symbol) = class
            .id
            .as_ref()
            .filter(|_| class.is_declaration())
            .and_then(|id| id.symbol_id.get())
        else {
            return false;
        };
        scoping
            .get_resolved_references(symbol)
            .any(oxc_semantic::Reference::is_write)
    })
}

/// ESLint finds the scope of a decorator written before `export` through the parents, which is the class's, so it sees
/// the class's type parameters; the engine looks the scope up by text offset, and the decorator lies before the class.
fn decorator_names_type_parameter(semantic: &Semantic) -> bool {
    semantic.nodes().iter().any(|node| {
        let AstKind::Class(class) = node.kind() else {
            return false;
        };
        let Some(parameters) = &class.type_parameters else {
            return false;
        };
        let names: Vec<&str> = parameters
            .params
            .iter()
            .map(|parameter| parameter.name.name.as_str())
            .collect();
        class
            .decorators
            .iter()
            .filter(|decorator| decorator.span.start < class.span.start)
            .any(|decorator| names_used_within(semantic, decorator.span, &names))
    })
}

/// ESLint defines a variable for an enum member named by a string, which the engine finds no definition for.
fn string_enum_member_used_by_name(semantic: &Semantic) -> bool {
    semantic.nodes().iter().any(|node| {
        let AstKind::TSEnumDeclaration(declaration) = node.kind() else {
            return false;
        };
        let mut names: Vec<&str> = Vec::new();
        for member in &declaration.body.members {
            if let TSEnumMemberName::String(text) | TSEnumMemberName::ComputedString(text) = &member.id {
                names.extend(text.value.as_str());
            }
        }
        !names.is_empty() && names_used_within(semantic, declaration.span(), &names)
    })
}

/// oxc binds a sloppy-mode function declared in a block also in the enclosing function (Annex B.3.3), and resolves
/// uses after the block to it. ESLint's scope manager keeps the function in its block, so such a use is a global.
fn hoisted_block_function_used_outside(semantic: &Semantic) -> bool {
    let scoping = semantic.scoping();
    scoping.symbol_ids().any(|symbol| {
        let node = semantic.nodes().get_node(scoping.symbol_declaration(symbol));
        let block_function =
            matches!(node.kind(), AstKind::Function(function) if function.is_declaration() && function.body.is_some());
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

/// A name declared by a namespace without values (alone or with a type alias) has no value binding in oxc, so a value
/// use or write of it stays unresolved; ESLint's scope manager resolves it to the one value variable the namespace makes.
fn value_named_by_types_only(semantic: &Semantic) -> bool {
    let scoping = semantic.scoping();
    semantic.nodes().iter().any(|node| {
        let AstKind::IdentifierReference(identifier) = node.kind() else {
            return false;
        };
        let reference = scoping.get_reference(identifier.reference_id());
        if reference.symbol_id().is_some() || reference.flags().is_type() {
            return false;
        }
        scoping
            .scope_ancestors(node.scope_id())
            .find_map(|scope| scoping.get_binding(scope, identifier.name))
            .is_some_and(|symbol| {
                let flags = scoping.symbol_flags(symbol);
                flags.contains(SymbolFlags::NamespaceModule) && !flags.intersects(SymbolFlags::Value)
            })
    })
}
