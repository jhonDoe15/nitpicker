//! `variable.scope.variableScope.block` of ESLint's scope manager, read off the node that declares the variable.
use super::is_function;
use crate::typescript::rules::support::scope::{Def, DefKind};
use crate::typescript::rules::support::view::Node;

const SCOPE_BLOCKS: [&str; 3] = ["Program", "StaticBlock", "TSModuleBlock"];

/// The function, program, class static block or namespace body whose scope owns the variable a definition declares.
pub fn variable_scope_block<'s>(definition: &Def<'s>) -> Option<Node<'s>> {
    let mut outwards = definition.name.ancestors();
    if definition.kind == DefKind::FunctionName {
        outwards.next();
    }
    outwards.find(|ancestor| is_function(*ancestor) || SCOPE_BLOCKS.contains(&ancestor.kind()))
}
