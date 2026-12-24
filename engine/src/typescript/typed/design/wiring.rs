//! Whether a class or a module does more than hold what it calls and declare functions.
use super::syntax::*;
use crate::typescript::types::nodes::ROOT;
use crate::typescript::types::tables::kind as K;

fn is_decorated(t: T, node: u32) -> bool {
    has_modifier(t, node, K::DECORATOR) || descendants(t, node).into_iter().any(|child| has_modifier(t, child, K::DECORATOR))
}

fn assigns(t: T, statement: u32) -> bool {
    if t.kind(statement) != K::EXPRESSION_STATEMENT {
        return false;
    }
    let Some(value) = expression(t, statement) else { return false };
    if t.kind(value) == K::CALL_EXPRESSION {
        let to_super = expression(t, value).is_some_and(|callee| t.kind(callee) == K::SUPER_KEYWORD);
        return to_super && t.listed(value, "arguments").is_empty();
    }
    t.kind(value) == K::BINARY_EXPRESSION
        && operator_token(t, value) == K::EQUALS_TOKEN
        && t.child(value, "right").is_some_and(|right| t.kind(right) == K::IDENTIFIER)
}

fn member_adds(t: T, member: u32) -> bool {
    match t.kind(member) {
        K::PROPERTY_DECLARATION => t.child(member, "initializer").is_some_and(|value| matches!(t.kind(value), K::NEW_EXPRESSION | K::CALL_EXPRESSION)),
        K::CONSTRUCTOR => t.child(member, "body").is_some_and(|body| !t.listed(body, "statements").into_iter().all(|statement| assigns(t, statement))),
        kind => kind == K::CLASS_STATIC_BLOCK_DECLARATION,
    }
}

fn is_plain(t: T, statement: u32) -> bool {
    match t.kind(statement) {
        K::EXPORT_DECLARATION => t.child(statement, "moduleSpecifier").is_none(),
        K::VARIABLE_STATEMENT => t.child(statement, "declarationList").is_some_and(|list| {
            t.listed(list, "declarations").into_iter().all(|declaration| is_function_value(t, t.child(declaration, "initializer")))
        }),
        kind => matches!(kind, K::IMPORT_DECLARATION | K::FUNCTION_DECLARATION | K::INTERFACE_DECLARATION | K::TYPE_ALIAS_DECLARATION | K::END_OF_FILE),
    }
}

pub fn adds(t: T, node: u32) -> bool {
    if node == ROOT {
        return !t.listed(ROOT, "statements").into_iter().all(|statement| is_plain(t, statement));
    }
    t.kind(node) == K::CLASS_DECLARATION
        && (heritage_clauses(t, node).into_iter().next().is_some() || is_decorated(t, node) || t.listed(node, "members").into_iter().any(|member| member_adds(t, member)))
}
