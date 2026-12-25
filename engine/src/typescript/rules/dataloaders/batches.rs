//! `batch-functions.mts`: the batch function of a `new DataLoader(...)` and the values it returns.
use crate::typescript::rules::security_values::is_function_node;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::test_quality::test_calls::resolve_function;
use crate::typescript::rules::writes::imports::ImportedBinding;
use std::collections::HashMap;

const PACKAGE: &str = "dataloader";

pub struct Batch<'s> {
    pub function: Node<'s>,
    pub keys: String,
}

/// `batchOf`: the constructor is a name imported from `dataloader` and its first argument a function, inline or a
/// constant, whose first parameter is a plain name.
pub fn batch_of<'s>(
    construct: Node<'s>,
    imports: &HashMap<String, ImportedBinding>,
    scopes: &Scopes<'_, 's>,
) -> Option<Batch<'s>> {
    let callee = construct.node("callee").filter(|callee| callee.is("Identifier"))?;
    if imports
        .get(callee.name()?.as_ref())
        .map(|binding| binding.module.as_str())
        != Some(PACKAGE)
    {
        return None;
    }
    let first = construct.nodes("arguments").first().copied();
    let function = match first {
        Some(first) if is_function_node(first) => first,
        _ => resolve_function(scopes, first).filter(|function| is_function_node(*function))?,
    };
    let param = function
        .nodes("params")
        .first()
        .copied()
        .filter(|param| param.is("Identifier"))?;
    Some(Batch {
        function,
        keys: param.name()?.into_owned(),
    })
}

/// `returnedValues`: the body of an arrow with an expression body, else the argument of every `return` outside
/// nested functions, breadth first.
pub fn returned_values(function: Node) -> Vec<Node> {
    let Some(body) = function.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    let mut found = Vec::new();
    let mut pending = body.nodes("body");
    let mut index = 0;
    while index < pending.len() {
        let node = pending[index];
        index += 1;
        match node.node("argument").filter(|_| node.is("ReturnStatement")) {
            Some(argument) => found.push(argument),
            None if node.is("ReturnStatement") || !is_function_node(node) => pending.extend(node.children()),
            None => {}
        }
    }
    found
}
