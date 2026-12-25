//! `arrays/sources/chunk-callers.mts`: a function of the file whose every call passes one chunk of a list.
use super::chunks::{chunked_callback, is_chunk_loop, is_limited_loader};
use super::fixed_lists::is_fixed_list;
use crate::typescript::rules::queries::in_memory::result_uses::outer_of;
use crate::typescript::rules::security_values::{defs, is_function_node, unwrapped};
use crate::typescript::rules::support::scope::{Def, DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::whole_lists::references_of;

const EXPORTS: [&str; 2] = ["ExportNamedDeclaration", "ExportDefaultDeclaration"];

/// `soleDefinition`: the definition of a name that is declared once.
pub fn sole_definition<'s>(scopes: &Scopes<'_, 's>, name: Node<'s>) -> Option<Def<'s>> {
    let mut definitions = defs(scopes, name);
    if definitions.len() == 1 {
        definitions.pop()
    } else {
        None
    }
}

fn function_binding(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let declarator = function.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

fn is_exported_name(name: Node) -> bool {
    let Some(parent) = name.parent() else { return false };
    let declaration = if parent.is("VariableDeclarator") {
        parent.parent()
    } else {
        Some(parent)
    };
    declaration
        .and_then(|declaration| declaration.parent())
        .is_some_and(|statement| EXPORTS.contains(&statement.kind()))
}

fn is_chunk_name<'s>(scopes: &Scopes<'_, 's>, name: Node<'s>) -> bool {
    let Some(definition) = sole_definition(scopes, name) else {
        return false;
    };
    if definition.kind == DefKind::Parameter {
        let function = definition.node;
        return is_function_node(function)
            && function.nodes("params").first() == Some(&definition.name)
            && chunked_callback(scopes, function);
    }
    let statement = definition
        .node
        .parent()
        .filter(|_| definition.kind == DefKind::Variable)
        .and_then(|declaration| declaration.parent());
    statement.is_some_and(|statement| is_chunk_loop(scopes, statement))
}

fn is_chunk_part<'s>(scopes: &Scopes<'_, 's>, argument: Node<'s>) -> bool {
    let target = unwrapped(argument);
    is_fixed_list(scopes, target) || (target.is("Identifier") && is_chunk_name(scopes, target))
}

fn passes_chunk<'s>(scopes: &Scopes<'_, 's>, used: Node<'s>, index: usize) -> bool {
    let callee = outer_of(used);
    if is_limited_loader(scopes, callee) {
        return index == 0;
    }
    let Some(call) = callee
        .parent()
        .filter(|call| call.is("CallExpression") && call.node("callee") == Some(callee))
    else {
        return false;
    };
    let arguments = call.nodes("arguments");
    let given = arguments.get(..=index);
    given.is_some_and(|given| {
        given.iter().all(|argument| !argument.is("SpreadElement")) && is_chunk_part(scopes, given[index])
    })
}

/// `onlyGetsChunks`: whether every call of the function that has `name` as a parameter passes one chunk of a list.
pub fn only_gets_chunks<'s>(scopes: &Scopes<'_, 's>, name: Node<'s>) -> bool {
    let Some(definition) = sole_definition(scopes, name).filter(|definition| definition.kind == DefKind::Parameter)
    else {
        return false;
    };
    let function = definition.node;
    if !is_function_node(function) {
        return false;
    }
    let index = function
        .nodes("params")
        .iter()
        .position(|param| *param == definition.name);
    let binding = function_binding(function).filter(|binding| !is_exported_name(*binding));
    let (Some(index), Some(binding)) = (index, binding) else {
        return false;
    };
    let uses: Vec<Node> = references_of(scopes, binding)
        .into_iter()
        .map(|reference| reference.identifier)
        .filter(|identifier| *identifier != binding)
        .collect();
    !uses.is_empty() && uses.into_iter().all(|used| passes_chunk(scopes, used, index))
}
