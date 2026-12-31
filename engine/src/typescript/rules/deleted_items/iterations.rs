//! Callback iterations, `for...of` loops and indexed `for` loops over arrays whose element type has a deleted or
//! visibility flag, and whether each skips the flagged elements.
use super::flags::{Flag, assigns_flag, flag_of, mentions_flag};
use super::including::{Slot, includes_deleted, inner_receiver, parameter_slot};
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{
    breadth_first_of, is_callback, member_name, text_of, without_parentheses,
};
use crate::typescript::rules::queries::soft_delete::columns::is_helper_name;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::kind as k;

const CALLBACK_METHODS: [&str; 10] = [
    "map",
    "filter",
    "some",
    "every",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "forEach",
    "flatMap",
];

#[derive(Clone)]
pub struct Iteration {
    pub node: At,
    pub kind: String,
    pub flag: Flag,
    pub guarded: bool,
    /// The element type without null and undefined, printed only for a finding.
    pub element: Type,
    pub includes_deleted: bool,
    pub slot: Option<Slot>,
}

struct Parts {
    node: At,
    body: At,
    receiver: At,
    kind: String,
}

fn is_helper_reference(node: &At) -> bool {
    if node.is(k::PROPERTY_ACCESS_EXPRESSION) {
        return is_helper_name(member_name(node).as_deref());
    }
    node.is(k::IDENTIFIER) && is_helper_name(node.text().as_deref())
}

fn calls_helper_on(body: &At, element_names: &[String]) -> bool {
    breadth_first_of(body, &[k::CALL_EXPRESSION]).iter().any(|node| {
        let helper = node
            .child("expression")
            .is_some_and(|callee| is_helper_reference(&callee));
        helper
            && node
                .listed("arguments")
                .iter()
                .any(|argument| element_names.iter().any(|name| name == text_of(argument)))
    })
}

/// `destructuresFlag`: the item is taken apart by a pattern that reads the flag, under any name.
fn destructures_flag(element: &At, name: &str) -> bool {
    let pattern = if element.is(k::PARAMETER) {
        element.child("name")
    } else {
        Some(element.clone())
    };
    pattern.is_some_and(|pattern| pattern.is(k::OBJECT_BINDING_PATTERN) && mentions_flag(&pattern, name))
}

fn callback_reads(callback: &At, name: &str) -> bool {
    callback.child("body").is_some_and(|body| mentions_flag(&body, name))
        || callback
            .listed("parameters")
            .iter()
            .any(|parameter| destructures_flag(parameter, name))
}

fn call_guards(call: &At, name: &str) -> bool {
    let callee = call.child("expression");
    let method = callee.as_ref().and_then(member_name);
    let arguments = call.listed("arguments");
    let callback = arguments.iter().find(|argument| is_callback(argument));
    let named = method.or_else(|| {
        callee
            .filter(|callee| callee.is(k::IDENTIFIER))
            .and_then(|callee| callee.text())
    });
    callback.is_some_and(|callback| callback_reads(callback, name))
        || is_helper_name(named.as_deref())
        || arguments.iter().any(is_helper_reference)
}

fn receiver_guards(receiver: &At, name: &str) -> bool {
    let mut current = Some(without_parentheses(receiver));
    while let Some(node) = current.take().filter(|node| node.is(k::CALL_EXPRESSION)) {
        if call_guards(&node, name) {
            return true;
        }
        let outer = || {
            node.child("expression")
                .filter(|callee| callee.is(k::PROPERTY_ACCESS_EXPRESSION))
                .and_then(|callee| callee.child("expression"))
        };
        current = inner_receiver(&node)
            .or_else(outer)
            .map(|inner| without_parentheses(&inner));
    }
    false
}

fn is_array(types: &mut Types, kind: &Type) -> bool {
    types.is_array_type(kind) || types.is_tuple_type(kind)
}

fn is_array_at(types: &mut Types, node: &At) -> bool {
    types
        .type_at_handle(&node.handle())
        .is_some_and(|kind| is_array(types, &kind))
}

fn describe(types: &mut Types, element: &At, parts: Parts, element_names: &[String]) -> Option<Iteration> {
    let found = types.type_at_handle(&element.handle())?;
    let kind = types.non_nullable(&found)?;
    let flag = flag_of(types, &kind, element)?;
    if assigns_flag(&parts.body, flag.name) {
        return None;
    }
    let guarded = flag.narrowed
        || mentions_flag(&parts.body, flag.name)
        || destructures_flag(element, flag.name)
        || calls_helper_on(&parts.body, element_names)
        || receiver_guards(&parts.receiver, flag.name);
    let includes_deleted = includes_deleted(types, &parts.receiver);
    let slot = parameter_slot(types, &parts.receiver);
    Some(Iteration {
        node: parts.node,
        kind: parts.kind,
        flag,
        guarded,
        element: kind,
        includes_deleted,
        slot,
    })
}

/// `nameOf`: the declared name, or the rest binding of a pattern, which holds the other fields of the item.
fn item_names(declaration: &At) -> Vec<String> {
    match declaration
        .child("name")
        .filter(|name| name.is(k::OBJECT_BINDING_PATTERN))
    {
        Some(pattern) => pattern
            .listed("elements")
            .iter()
            .filter(|element| element.child("dotDotDotToken").is_some())
            .flat_map(identifier_name)
            .collect(),
        None => identifier_name(declaration),
    }
}

fn identifier_name(declaration: &At) -> Vec<String> {
    declaration
        .child("name")
        .filter(|name| name.is(k::IDENTIFIER))
        .and_then(|name| name.text())
        .into_iter()
        .collect()
}

fn is_written(access: &At) -> bool {
    access.parent().is_some_and(|parent| {
        parent.is(k::BINARY_EXPRESSION)
            && parent.child("left").is_some_and(|left| left.same(access))
            && parent
                .child("operatorToken")
                .is_some_and(|token| token.is(k::EQUALS_TOKEN))
    })
}

fn index_variable(node: &At) -> Option<String> {
    let initializer = node
        .child("initializer")
        .filter(|initializer| initializer.is(k::VARIABLE_DECLARATION_LIST))?;
    let declaration = initializer.listed("declarations").into_iter().next()?;
    declaration
        .child("name")
        .filter(|name| name.is(k::IDENTIFIER))
        .and_then(|name| name.text())
}

fn indexed_reads(types: &mut Types, node: &At, index: &str) -> Vec<At> {
    let Some(statement) = node.child("statement") else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for current in breadth_first_of(&statement, &[k::ELEMENT_ACCESS_EXPRESSION]) {
        let argument = current
            .child("argumentExpression")
            .filter(|argument| argument.is(k::IDENTIFIER));
        let matched = argument.and_then(|argument| argument.text()).as_deref() == Some(index) && !is_written(&current);
        if matched
            && current
                .child("expression")
                .is_some_and(|object| is_array_at(types, &object))
        {
            found.push(current);
        }
    }
    found
}

fn element_names_of(access: &At) -> Vec<String> {
    let assigned = access
        .parent()
        .filter(|parent| parent.is(k::VARIABLE_DECLARATION))
        .map_or_default(|parent| identifier_name(&parent));
    std::iter::once(text_of(access).to_string()).chain(assigned).collect()
}

fn indexed_iteration(types: &mut Types, node: &At) -> Option<Iteration> {
    let index = index_variable(node)?;
    for access in indexed_reads(types, node, &index) {
        let Some(receiver) = access.child("expression") else {
            continue;
        };
        let parts = Parts {
            node: node.clone(),
            body: node.clone(),
            receiver,
            kind: "for".to_string(),
        };
        if let Some(found) = describe(types, &access, parts, &element_names_of(&access)) {
            return Some(found);
        }
    }
    None
}

fn callback_iteration(types: &mut Types, node: &At) -> Option<Iteration> {
    let callee = node.child("expression")?;
    let method = member_name(&callee).filter(|method| CALLBACK_METHODS.contains(&method.as_str()))?;
    let callback = node.listed("arguments").into_iter().next().filter(is_callback)?;
    let parameter = callback.listed("parameters").into_iter().next()?;
    let receiver = callee.child("expression")?;
    if !is_array_at(types, &receiver) {
        return None;
    }
    let body = callback.child("body")?;
    let names = item_names(&parameter);
    describe(
        types,
        &parameter,
        Parts {
            node: node.clone(),
            body,
            receiver,
            kind: method,
        },
        &names,
    )
}

fn loop_iteration(types: &mut Types, node: &At) -> Option<Iteration> {
    let initializer = node
        .child("initializer")
        .filter(|initializer| initializer.is(k::VARIABLE_DECLARATION_LIST))?;
    let declaration = initializer.listed("declarations").into_iter().next()?;
    let names = item_names(&declaration);
    let parts = Parts {
        node: node.clone(),
        body: node.child("statement")?,
        receiver: node.child("expression")?,
        kind: "for...of".to_string(),
    };
    let pattern = declaration.child("name").filter(|name| !name.is(k::IDENTIFIER));
    describe(types, pattern.as_ref().unwrap_or(&declaration), parts, &names)
}

fn iteration_at(types: &mut Types, node: &At) -> Option<Iteration> {
    match node.kind() {
        k::CALL_EXPRESSION => callback_iteration(types, node),
        k::FOR_STATEMENT => indexed_iteration(types, node),
        k::FOR_OF_STATEMENT => loop_iteration(types, node),
        _ => None,
    }
}

/// `iterationsIn`: the file's iterations over flagged element types, in the plugin's queue order.
pub fn iterations_in(types: &mut Types, root: &At) -> Vec<Iteration> {
    let mut found = Vec::new();
    let kinds = [k::CALL_EXPRESSION, k::FOR_STATEMENT, k::FOR_OF_STATEMENT];
    for node in breadth_first_of(root, &kinds) {
        if let Some(iteration) = iteration_at(types, &node) {
            found.push(iteration);
        }
        if types.refused.is_some() {
            break;
        }
    }
    found
}
