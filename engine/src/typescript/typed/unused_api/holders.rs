//! The variables, lists, objects and calls that hold an element or the function that gives it back.
use super::origins::KEEPING;
use super::placement::{called, is_operator};
use super::reads::below;
use super::syntax::{callee_name, literal_key_name, text, unwrap_expression};
use super::uses::{ASSIGNING, Uses, function_around};
use crate::typescript::types::nodes::{NodeTable, ROOT};
use crate::typescript::types::tables::kind as K;

/// The variable that a declaration, an assignment or `list.push(...)` around `node` gives the value to.
pub fn holder_of(table: &NodeTable, parent: u32, node: u32) -> Option<u32> {
    let name = match table.kind(parent) {
        K::VARIABLE_DECLARATION => table.child(parent, "name"),
        K::BINARY_EXPRESSION if is_operator(table, parent, &ASSIGNING) => table.child(parent, "left"),
        K::CALL_EXPRESSION if table.child(parent, "expression") != Some(node) => table
            .child(parent, "expression")
            .filter(|_| called(table, parent).is_some_and(|name| name == "push" || name == "unshift"))
            .and_then(|callee| table.child(callee, "expression")),
        _ => None,
    };
    name.filter(|name| table.kind(*name) == K::IDENTIFIER)
}

/// The places where a component is called like a function, which gives its element to the caller.
pub fn calls_of(uses: &Uses, function: u32) -> Vec<u32> {
    let table = uses.table;
    let outer = std::iter::successors(table.parent(function), |node| table.parent(*node));
    let holder = outer
        .take_while(|node| table.kind(*node) == K::VARIABLE_DECLARATION || unwrap_expression(table, *node) != *node)
        .find(|node| table.kind(*node) == K::VARIABLE_DECLARATION);
    let name = table
        .child(function, "name")
        .or_else(|| holder.and_then(|holder| table.child(holder, "name")));
    let found = name
        .filter(|_| table.kind(function) != K::METHOD_DECLARATION)
        .and_then(|name| uses.of_variable(name));
    let mut found = found.unwrap_or_default();
    found.retain(|node| {
        table.parent(*node).is_some_and(|parent| {
            table.kind(parent) == K::CALL_EXPRESSION && table.child(parent, "expression") == Some(*node)
        })
    });
    found
}

pub fn is_in_object(table: &NodeTable, member: u32) -> bool {
    table
        .parent(member)
        .is_some_and(|object| table.kind(object) == K::OBJECT_LITERAL_EXPRESSION)
}

/// `list.filter`, whose call gives values of the list back.
pub fn is_kept_by(table: &NodeTable, access: u32) -> bool {
    table.kind(access) == K::PROPERTY_ACCESS_EXPRESSION
        && callee_name(table, access).is_some_and(|name| KEEPING.contains(&name.as_str()))
        && table
            .parent(access)
            .is_some_and(|call| table.child(call, "expression") == Some(access))
}

/// `list.filter(isShown)`, where a function by its name tells which values are kept.
pub fn is_kept_by_name(table: &NodeTable, access: u32) -> bool {
    let given = table
        .parent(access)
        .map(|call| table.listed(call, "arguments"))
        .unwrap_or_default();
    given
        .first()
        .is_some_and(|first| matches!(table.kind(*first), K::IDENTIFIER | K::PROPERTY_ACCESS_EXPRESSION))
}

/// Whether the call at `parent` calls the function that `node` stands for, or gives it to code that calls it at once.
pub fn is_called_by(table: &NodeTable, parent: u32, node: u32) -> bool {
    table.kind(parent) == K::CALL_EXPRESSION
        && (table.child(parent, "expression") == Some(node)
            || called(table, parent).is_some_and(|name| ["flatMap", "map", "useMemo"].contains(&name.as_str())))
}

/// The name of the variable that holds the object which `member` is written in.
pub fn object_holder(table: &NodeTable, member: u32) -> Option<u32> {
    let mut object = table.parent(member)?;
    while let Some(outer) = table
        .parent(object)
        .filter(|outer| unwrap_expression(table, *outer) != *outer)
    {
        object = outer;
    }
    table
        .parent(object)
        .filter(|holder| table.kind(*holder) == K::VARIABLE_DECLARATION)
        .and_then(|holder| table.child(holder, "name"))
        .filter(|name| table.kind(*name) == K::IDENTIFIER)
}

/// Whether the function around `node` gets the value of this identifier from its callers.
fn is_given(table: &NodeTable, identifier: u32) -> bool {
    let name = text(table, identifier);
    let mut function = function_around(table, identifier);
    while function != ROOT {
        let mut own = below(table, function)
            .into_iter()
            .filter(|node| function_around(table, *node) == function);
        let declaration = own.find(|node| {
            matches!(
                table.kind(*node),
                K::PARAMETER | K::BINDING_ELEMENT | K::VARIABLE_DECLARATION
            ) && table.child(*node, "name").is_some_and(|own| text(table, own) == name)
        });
        if let Some(declaration) = declaration {
            return table.kind(declaration) != K::VARIABLE_DECLARATION;
        }
        function = function_around(table, function);
    }
    false
}

/// Whether a call calls a function that the code around it is given: `render(...)`, `props.render(...)`.
pub fn calls_given(table: &NodeTable, call: u32) -> bool {
    let Some(mut root) = table.child(call, "expression") else {
        return false;
    };
    while table.kind(root) == K::PROPERTY_ACCESS_EXPRESSION {
        let Some(object) = table.child(root, "expression") else {
            return false;
        };
        if table.kind(object) == K::THIS_KEYWORD {
            return callee_name(table, root).as_deref() == Some("props");
        }
        root = unwrap_expression(table, object);
    }
    table.kind(root) == K::IDENTIFIER && is_given(table, root)
}

/// Where a member of an object that a variable holds is read, by its name or by a key worked out at run time; none
/// when the object itself goes further.
pub fn object_places(uses: &Uses, member: u32) -> Option<Vec<u32>> {
    let table = uses.table;
    let key = table
        .child(member, "name")
        .and_then(|name| literal_key_name(table, name));
    let name = object_holder(table, member)?;
    let mut found = Vec::new();
    for used in uses.of_variable(name)? {
        let access = table
            .parent(used)
            .filter(|access| table.child(*access, "expression") == Some(used))?;
        match table.kind(access) {
            K::ELEMENT_ACCESS_EXPRESSION => found.push(access),
            K::PROPERTY_ACCESS_EXPRESSION => {
                let read = callee_name(table, access);
                found.extend((key.is_none() || read == key).then_some(access));
            }
            _ => return None,
        }
    }
    Some(found)
}
