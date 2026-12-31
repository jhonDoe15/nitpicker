//! The kinds of type is-immutable-type 5.0.4 (BSD-3-Clause) tells apart in `taskTriage`, and the tasks each one
//! pushes: union members, conditional branches, tuples and arrays, object properties, type arguments and index
//! signatures.
use super::walk::{Next, Stage};
use super::{IMMUTABLE, MUTABLE, READONLY_DEEP, READONLY_SHALLOW, Walker};
use crate::typescript::types::nodes::NodeTable;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind, object_flags, type_flags};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// A node of any file of the program.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct NodeRef {
    pub path: Rc<str>,
    pub index: u32,
}

/// A type and the type node it was written as, when there is one.
#[derive(Clone)]
pub struct Data {
    pub kind: Type,
    pub node: Option<NodeRef>,
}

/// `TypeFlags.Intrinsic` of TypeScript 6, which has no `Intrinsic` member of its own in TypeScript 7.
pub fn is_error_type(kind: &Type) -> bool {
    kind.flags & type_flags::INTRINSIC != 0 && kind.intrinsic_name.as_deref() == Some("error")
}

/// `getTypeData`, which throws on the error type: the file goes back to the plugin rule.
pub fn data(walker: &mut Walker, kind: Type, node: Option<NodeRef>) -> Option<Data> {
    if is_error_type(&kind) {
        walker.types.refuse("ErrorType encountered.");
        return None;
    }
    Some(Data { kind, node })
}

impl Walker<'_> {
    pub fn table(&mut self, node: &NodeRef) -> Option<Arc<NodeTable>> {
        self.types.table_of(&node.path)
    }

    pub fn child(&mut self, node: &NodeRef, name: &str) -> Option<NodeRef> {
        let table = self.table(node)?;
        table.child(node.index, name).map(|index| NodeRef {
            path: Rc::clone(&node.path),
            index,
        })
    }

    pub fn node_kind(&mut self, node: &NodeRef) -> u32 {
        self.table(node).map_or(0, |table| table.kind(node.index))
    }

    fn push_all(&mut self, reducer: usize, children: &[usize]) {
        self.stack.push(reducer);
        self.stack.extend_from_slice(children);
    }

    /// Pushes a reducer of `children` under `state`, and the children after it.
    pub fn push_reduced(&mut self, state: usize, children: Vec<usize>, keeps_max: bool) {
        let reducer = self.reducer(state, children.clone(), keeps_max);
        self.push_all(reducer, &children);
    }
}

fn is_reference(kind: &Type) -> bool {
    kind.flags & type_flags::OBJECT != 0 && kind.object_flags & object_flags::REFERENCE != 0
}

pub fn triage(walker: &mut Walker, state: usize, data: &Data) {
    let kind = &data.kind;
    if kind.flags & type_flags::UNION != 0 {
        super::nodes::union(walker, state, data);
    } else if kind.flags & type_flags::INTERSECTION != 0 {
        object(walker, state, data);
    } else if kind.flags & type_flags::CONDITIONAL != 0 {
        super::nodes::conditional(walker, state, data);
    } else if is_function(walker, kind) {
        walker.tasks[state].immutability = IMMUTABLE;
    } else if kind.is_tuple {
        match walker.types.target_shape(kind) {
            Some(target) if target.readonly => array(walker, state, data),
            Some(_) => walker.tasks[state].immutability = MUTABLE,
            None => walker.types.refuse("a tuple type without its target"),
        }
    } else if walker.types.is_array_type(kind) {
        array(walker, state, data);
    } else if kind.flags & type_flags::OBJECT != 0 {
        object(walker, state, data);
    } else {
        walker.tasks[state].immutability = IMMUTABLE;
    }
}

fn is_function(walker: &mut Walker, kind: &Type) -> bool {
    walker.types.signature_count(kind, false) > 0 && walker.types.members(kind).is_empty()
}

fn array(walker: &mut Walker, state: usize, data: &Data) {
    let settle = walker.check(state, Next::Settle);
    let arguments = walker.check(state, Next::ArrayArguments);
    walker.stack.extend([settle, arguments]);
    object(walker, state, data);
}

fn is_method_like(walker: &mut Walker, declarations: &[String]) -> bool {
    use crate::typescript::types::nodes::parse_handle;
    let mut tables = Vec::new();
    for declaration in declarations {
        let Some((index, declared, path)) = parse_handle(declaration) else {
            walker.types.refuse("a member declaration without a node");
            return false;
        };
        if declared == kind::METHOD_DECLARATION || declared == kind::METHOD_SIGNATURE {
            return true;
        }
        tables.push((index, declared, path.to_string()));
    }
    tables.into_iter().all(|(index, declared, path)| {
        declared == kind::PROPERTY_SIGNATURE
            && walker.types.table_of(&path).is_some_and(|table| {
                table
                    .child(index, "type")
                    .is_some_and(|written| table.kind(written) == kind::FUNCTION_TYPE)
            })
    })
}

fn is_private_name(walker: &mut Walker, declaration: Option<&String>) -> bool {
    use crate::typescript::types::nodes::parse_handle;
    let Some((index, _, path)) = declaration.and_then(|declaration| parse_handle(declaration)) else {
        return false;
    };
    let Some(table) = walker.types.table_of(path) else {
        return false;
    };
    table
        .child(index, "name")
        .is_some_and(|name| table.kind(name) == kind::PRIVATE_IDENTIFIER)
}

/// `handleTypeObject`.
pub fn object(walker: &mut Walker, state: usize, data: &Data) {
    walker.tasks[state].stage = Stage::Properties;
    walker.tasks[state].limits = (MUTABLE, walker.max);
    let after = walker.check(state, Next::AfterProperties);
    walker.stack.push(after);
    let members = walker.types.members(&data.kind);
    for member in members.iter() {
        let length_of_tuple = member.escaped == "length" && data.kind.is_tuple;
        if walker.types.is_property_readonly_in_type(&data.kind, &member.escaped) || length_of_tuple {
            continue;
        }
        if is_private_name(walker, member.value_declaration.as_ref()) {
            continue;
        }
        if !member.declarations.is_empty() && is_method_like(walker, &member.declarations) {
            let limits = &mut walker.tasks[state].limits;
            limits.1 = super::walk::least(limits.1, READONLY_DEEP);
            continue;
        }
        walker.tasks[state].immutability = MUTABLE;
        return;
    }
    let written = property_nodes(walker, data.node.as_ref());
    let mut children = Vec::new();
    for member in members.iter() {
        if is_symbol_name(&member.escaped) {
            continue;
        }
        let Some(property) = walker.types.property_type(&data.kind, &member.name()) else {
            continue;
        };
        if is_error_type(&property) {
            continue;
        }
        let node = written.get(&member.escaped).cloned();
        children.push(walker.task(Data { kind: property, node }));
    }
    if !children.is_empty() {
        walker.tasks[state].limits.0 = READONLY_SHALLOW;
        walker.push_reduced(state, children, false);
    }
}

/// Names of symbol-keyed and private members, whose types `getTypeOfPropertyOfType` of type-utils asks with
/// `getDeclaredTypeOfSymbol`, which gives the error type for a property: such members get no task.
fn is_symbol_name(escaped: &str) -> bool {
    escaped.starts_with("__@") || escaped.starts_with("__#")
}

const HAS_TYPE: [u32; 11] = [
    kind::TYPE_PREDICATE,
    kind::PARENTHESIZED_TYPE,
    kind::TYPE_OPERATOR,
    kind::MAPPED_TYPE,
    kind::FUNCTION_TYPE,
    kind::CONSTRUCTOR_TYPE,
    kind::JS_DOC_TYPE_EXPRESSION,
    kind::JS_DOC_NULLABLE_TYPE,
    kind::JS_DOC_NON_NULLABLE_TYPE,
    kind::JS_DOC_OPTIONAL_TYPE,
    kind::JS_DOC_VARIADIC_TYPE,
];

const NAMED_MEMBERS: [u32; 4] = [
    kind::PROPERTY_SIGNATURE,
    kind::METHOD_SIGNATURE,
    kind::GET_ACCESSOR,
    kind::SET_ACCESSOR,
];

/// The members of a type literal the type node holds as its `type`, by the text of their names.
fn property_nodes(walker: &mut Walker, node: Option<&NodeRef>) -> HashMap<String, NodeRef> {
    let mut found = HashMap::new();
    let Some(node) = node else { return found };
    let Some(table) = walker.table(node) else { return found };
    let has_type = HAS_TYPE.contains(&table.kind(node.index));
    let Some(literal) = table
        .child(node.index, "type")
        .filter(|literal| has_type && table.kind(*literal) == kind::TYPE_LITERAL)
    else {
        return found;
    };
    for member in table.listed(literal, "members") {
        if !NAMED_MEMBERS.contains(&table.kind(member)) {
            continue;
        }
        let (Some(name), Some(written)) = (table.child(member, "name"), table.child(member, "type")) else {
            continue;
        };
        found.insert(
            table.node_text(name).to_string(),
            NodeRef {
                path: Rc::clone(&node.path),
                index: written,
            },
        );
    }
    found
}

pub fn has_type_arguments(walker: &mut Walker, state: usize) -> bool {
    let Some(kind) = walker.tasks[state].data.as_ref().map(|data| data.kind.clone()) else {
        return false;
    };
    is_reference(&kind) && !walker.types.type_arguments(&kind).is_empty()
}

/// `handleTypeArguments`.
pub fn type_arguments(walker: &mut Walker, state: usize) {
    let Some(kind) = walker.tasks[state].data.as_ref().map(|data| data.kind.clone()) else {
        return;
    };
    let mut children = Vec::new();
    for argument in walker.types.type_arguments(&kind) {
        let Some(argument) = data(walker, argument, None) else {
            return;
        };
        children.push(walker.task(argument));
    }
    walker.push_reduced(state, children, false);
}

/// The types whose index signatures count, with the type nodes they were written as.
fn indexed(walker: &mut Walker, state: usize) -> Vec<(Type, Option<NodeRef>)> {
    let Some(data) = walker.tasks[state].data.clone() else {
        return Vec::new();
    };
    if data.kind.flags & type_flags::INTERSECTION == 0 {
        return vec![(data.kind, data.node)];
    }
    let nodes = data.node.as_ref().and_then(|node| {
        let table = walker.table(node)?;
        let listed = matches!(table.kind(node.index), kind::UNION_TYPE | kind::INTERSECTION_TYPE);
        listed.then(|| {
            table
                .listed(node.index, "types")
                .into_iter()
                .map(|index| NodeRef {
                    path: Rc::clone(&node.path),
                    index,
                })
                .collect::<Vec<_>>()
        })
    });
    let parts = walker.types.parts(&data.kind).to_vec();
    parts
        .into_iter()
        .enumerate()
        .map(|(position, part)| (part, nodes.as_ref().and_then(|nodes| nodes.get(position).cloned())))
        .collect()
}

/// `taskObjectIndexSignature`: the string index signatures now, the number ones when they do not settle it.
pub fn index_signatures(walker: &mut Walker, state: usize) {
    let settle = walker.check(state, Next::Settle);
    let numbers = walker.check(state, Next::NumberIndexes);
    walker.stack.extend([settle, numbers]);
    signatures_of_kind(walker, state, false);
}

pub fn number_index_signatures(walker: &mut Walker, state: usize) {
    signatures_of_kind(walker, state, true);
}

fn signatures_of_kind(walker: &mut Walker, state: usize, number: bool) {
    let mut children = Vec::new();
    for (kind, node) in indexed(walker, state) {
        let Some(part) = data(walker, kind, node) else { return };
        children.extend(index_tasks(walker, state, number, &part));
    }
    if !children.is_empty() {
        walker.push_reduced(state, children, true);
    }
}

/// `createIndexSignatureTaskStates`.
fn index_tasks(walker: &mut Walker, state: usize, number: bool, part: &Data) -> Vec<usize> {
    let Some(info) = walker.types.index_info(&part.kind, number) else {
        walker.tasks[state].immutability = f64::NAN;
        return Vec::new();
    };
    if !info.readonly {
        walker.tasks[state].immutability = MUTABLE;
        return Vec::new();
    }
    if walker.max <= READONLY_SHALLOW {
        walker.tasks[state].immutability = READONLY_SHALLOW;
        return Vec::new();
    }
    if info.value.id == part.kind.id {
        walker.tasks[state].immutability = walker.max;
        return Vec::new();
    }
    let Some(value) = data(walker, info.value, None) else {
        return Vec::new();
    };
    let child = walker.task(value);
    let shallow = walker.known(READONLY_SHALLOW);
    let reducer = walker.reducer(state, vec![shallow, child], true);
    vec![reducer, child]
}
