//! `cyclic-steps.mts`: whether an argument of a recursive call steps from the parameter to a neighbour along an
//! edge that can lead back (`cause`, `parents`, `deps`; for the compiler's `Type`, `types`, `target` and
//! `getTypeArguments`), through local variables, `for...of` loops and iteration callbacks.
use super::tree::{At, same_symbol, symbol_at, unwrap};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Symbol;
use crate::typescript::types::tables::kind;

const CYCLIC_PROPERTIES: [&str; 15] = [
    "cause",
    "causes",
    "parents",
    "references",
    "dependencies",
    "dependents",
    "deps",
    "importers",
    "imports",
    "edges",
    "links",
    "neighbors",
    "supertypes",
    "bases",
    "baseTypes",
];
const TYPE_PROPERTIES: [&str; 6] = [
    "types",
    "target",
    "constraint",
    "resolvedTypeArguments",
    "base",
    "supertype",
];
const TYPE_CALLS: [&str; 2] = ["getTypeArguments", "getBaseTypes"];
const ITERATORS: [&str; 7] = ["map", "filter", "some", "every", "find", "forEach", "flatMap"];
const MAX_DEPTH: usize = 4;

pub struct Scope<'p> {
    pub param: &'p Symbol,
    pub is_type: bool,
}

enum Advance {
    Step(String),
    Next(At),
    Stop,
}

fn is_param(types: &mut Types, expression: &At, scope: &Scope) -> bool {
    let inner = unwrap(expression);
    inner.is(kind::IDENTIFIER) && same_symbol(types, &inner, scope.param)
}

fn chain_step(types: &mut Types, expression: &At, scope: &Scope) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    let mut current = unwrap(expression);
    loop {
        if current.is(kind::PROPERTY_ACCESS_EXPRESSION) {
            names.push(current.child("name").map(|name| name.text()).unwrap_or_default());
        }
        let access = current.is(kind::PROPERTY_ACCESS_EXPRESSION) || current.is(kind::ELEMENT_ACCESS_EXPRESSION);
        match current.child("expression").filter(|_| access) {
            Some(inner) => current = unwrap(&inner),
            None => break,
        }
    }
    names.reverse();
    let known = names.iter().any(|name| {
        CYCLIC_PROPERTIES.contains(&name.as_str()) || (scope.is_type && TYPE_PROPERTIES.contains(&name.as_str()))
    });
    let found = current.is(kind::IDENTIFIER) && !names.is_empty() && known && same_symbol(types, &current, scope.param);
    found.then(|| format!("{}.{}", current.text(), names.join(".")))
}

fn callback_receiver(declaration: &At) -> Option<At> {
    let function = declaration
        .parent()
        .filter(|function| function.is(kind::ARROW_FUNCTION) || function.is(kind::FUNCTION_EXPRESSION))?;
    let call = function.parent().filter(|call| call.is(kind::CALL_EXPRESSION))?;
    let callee = call
        .child("expression")
        .filter(|callee| callee.is(kind::PROPERTY_ACCESS_EXPRESSION))?;
    let iterates = callee
        .child("name")
        .is_some_and(|name| ITERATORS.contains(&name.text().as_str()));
    let first = call
        .listed("arguments")
        .into_iter()
        .next()
        .is_some_and(|first| first.same(&function));
    if iterates && first {
        callee.child("expression")
    } else {
        None
    }
}

fn via_binding(types: &mut Types, declaration: &At, scope: &Scope) -> Option<String> {
    let name = declaration
        .child("propertyName")
        .or_else(|| declaration.child("name"))?;
    let text = name
        .is(kind::IDENTIFIER)
        .then(|| name.text())
        .filter(|text| CYCLIC_PROPERTIES.contains(&text.as_str()))?;
    let owner = declaration
        .parent()
        .and_then(|pattern| pattern.parent())
        .filter(|owner| owner.is(kind::VARIABLE_DECLARATION))?;
    let initializer = owner.child("initializer")?;
    is_param(types, &initializer, scope).then_some(text)
}

fn advance_declaration(types: &mut Types, declaration: &At, scope: &Scope) -> Advance {
    let next = if declaration.is(kind::VARIABLE_DECLARATION) {
        let looped = declaration
            .parent()
            .and_then(|list| list.parent())
            .filter(|statement| statement.is(kind::FOR_OF_STATEMENT));
        match looped {
            Some(statement) => statement.child("expression"),
            None => declaration.child("initializer"),
        }
    } else if declaration.is(kind::PARAMETER) {
        callback_receiver(declaration)
    } else if declaration.is(kind::BINDING_ELEMENT) {
        return via_binding(types, declaration, scope).map_or(Advance::Stop, Advance::Step);
    } else {
        None
    };
    next.map_or(Advance::Stop, Advance::Next)
}

fn advance_call(types: &mut Types, call: &At, scope: &Scope) -> Option<String> {
    let callee = call
        .child("expression")
        .filter(|callee| callee.is(kind::PROPERTY_ACCESS_EXPRESSION))?;
    let name = callee.child("name").map(|name| name.text())?;
    let first = call.listed("arguments").into_iter().next()?;
    let found = scope.is_type && TYPE_CALLS.contains(&name.as_str()) && is_param(types, &first, scope);
    found.then(|| format!("{name}({})", scope.param.name))
}

fn advance(types: &mut Types, expression: &At, scope: &Scope, depth: usize) -> Advance {
    let inner = unwrap(expression);
    if inner.is(kind::CALL_EXPRESSION) {
        return advance_call(types, &inner, scope).map_or(Advance::Stop, Advance::Step);
    }
    if inner.is(kind::IDENTIFIER) {
        let declaration = symbol_at(types, &inner).and_then(|symbol| symbol.value_declaration.clone());
        let declaration = declaration
            .filter(|_| depth <= MAX_DEPTH)
            .and_then(|handle| At::of_handle(types, &handle));
        return declaration.map_or(Advance::Stop, |declaration| {
            advance_declaration(types, &declaration, scope)
        });
    }
    chain_step(types, &inner, scope).map_or(Advance::Stop, Advance::Step)
}

/// `stepOf`: the edge an argument follows from the parameter, as the message names it.
pub fn step_of(types: &mut Types, expression: &At, scope: &Scope) -> Option<String> {
    let mut current = expression.clone();
    let mut depth = 0;
    loop {
        match advance(types, &current, scope, depth) {
            Advance::Step(via) => return Some(via),
            Advance::Stop => return None,
            Advance::Next(next) => {
                current = next;
                depth += 1;
            }
        }
    }
}
