//! The two variables ESLint keeps for a `var` that redeclares a `catch` parameter in the clause's body: the
//! parameter, which owns the names inside the body, the write of the `var` initializer included, and the function's
//! variable, which owns the rest and never sees that write. oxc binds the `var` name in the body to the parameter's
//! symbol, and also gives the function's symbol the write.
use crate::typescript::rules::fan_out::resolve::Env;
use crate::typescript::rules::runtime::processes::resolve::symbol_references;
use crate::typescript::rules::support::scope::{Def, DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;

const SCOPES: [&str; 6] = [
    "FunctionDeclaration",
    "FunctionExpression",
    "ArrowFunctionExpression",
    "StaticBlock",
    "TSModuleDeclaration",
    "Program",
];

/// The `catch` clause whose parameter has the name of a `var` declared in its body, outside nested functions.
fn catching_clause(name: Node) -> Option<Node> {
    let text = name.name()?;
    let declaration = name.ancestors().find(|node| node.is("VariableDeclaration"))?;
    if declaration.text("kind").as_deref() != Some("var") {
        return None;
    }
    for owner in declaration.ancestors() {
        if SCOPES.contains(&owner.kind()) {
            return None;
        }
        let param = owner
            .node("param")
            .filter(|param| owner.is("CatchClause") && param.is("Identifier"));
        if param.is_some_and(|param| param.name().as_deref() == Some(text.as_ref())) {
            return Some(owner);
        }
    }
    None
}

/// Whether oxc gave the parameter's symbol the `var` of its body.
fn is_merged(scopes: &Scopes, symbol: SymbolId) -> bool {
    let definitions = scopes.defs(symbol);
    definitions
        .iter()
        .any(|definition| definition.kind == DefKind::CatchClause)
        && definitions
            .iter()
            .any(|definition| definition.kind == DefKind::Variable)
}

/// The variable a declaration's name declares: for a `var` of a `catch` body that redeclares the parameter, the
/// function's variable, not the parameter.
pub fn declared_symbol<'v>(scopes: &Scopes<'_, 'v>, name: Node<'v>) -> Option<SymbolId> {
    let found = scopes.variable_named(name)?;
    let clause = catching_clause(name).filter(|_| is_merged(scopes, found));
    match clause.and_then(|clause| clause.parent()) {
        Some(statement) => scopes
            .variable_by_name(&name.name()?, statement.start())
            .or(Some(found)),
        None => Some(found),
    }
}

/// `variable.defs`: the parameter has only its own definition, the `var` belongs to the function's variable.
pub fn defs_of<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId) -> Vec<Def<'v>> {
    let definitions = scopes.defs(symbol);
    if !is_merged(scopes, symbol) {
        return definitions;
    }
    definitions
        .into_iter()
        .filter(|definition| definition.kind == DefKind::CatchClause)
        .collect()
}

/// `variable.references` out of the references oxc lists: the function's variable has no write at a `var` that the
/// parameter takes.
pub fn keep_references<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId, found: Vec<Reference<'v>>) -> Vec<Reference<'v>> {
    if is_merged(scopes, symbol) {
        return found;
    }
    found
        .into_iter()
        .filter(|reference| !(reference.write && catching_clause(reference.identifier).is_some()))
        .collect()
}

/// `variable.references` of a symbol, as ESLint lists them for the two variables of a redeclared catch parameter.
pub fn variable_references<'v>(env: Env<'_, '_, 'v>, anchor: Node<'v>, symbol: SymbolId) -> Vec<Reference<'v>> {
    keep_references(env.scopes, symbol, symbol_references(env, anchor, symbol))
}
