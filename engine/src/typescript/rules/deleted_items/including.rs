//! `including-deleted.mts`: collections named as holding deleted items on purpose (`itemsIncludingDeleted`,
//! `withDeleted`), followed through `const` initializers and chains, and parameters that every call fills with
//! such a collection.
use crate::typescript::rules::effects::flow::is_function_like;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{callee_name, without_parentheses};
use crate::typescript::rules::secrets::words::words_of;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::{kind as k, node_flags};
use std::collections::{HashMap, HashSet, VecDeque};

const INCLUDING: [&str; 4] = ["including", "include", "includes", "with"];
const COLLECTION_NOUNS: [&str; 7] = ["items", "elements", "list", "rows", "records", "entries", "nodes"];
const MAX_DEPTH: usize = 2;
const UNWRAPPED: [u32; 4] = [
    k::PARENTHESIZED_EXPRESSION,
    k::NON_NULL_EXPRESSION,
    k::AS_EXPRESSION,
    k::ELEMENT_ACCESS_EXPRESSION,
];

/// A parameter of a function: the function and the parameter's place.
#[derive(Clone)]
pub struct Slot {
    pub owner: At,
    pub position: usize,
}

/// `(path, index)` of a node, its identity across the run.
pub type NodeKey = (std::rc::Rc<str>, u32);

pub fn key_of(node: &At) -> NodeKey {
    (node.path.clone(), node.index)
}

fn names_include_deleted(name: &str) -> bool {
    let words = words_of(name);
    let last = words.len()
        - usize::from(
            words
                .last()
                .is_some_and(|word| COLLECTION_NOUNS.contains(&word.as_str())),
        );
    let at = |place: Option<usize>| place.and_then(|place| words.get(place)).map(String::as_str);
    at(last.checked_sub(1)) == Some("deleted") && INCLUDING.contains(&at(last.checked_sub(2)).unwrap_or_default())
}

/// `checker.getSymbolAtLocation(identifier)?.valueDeclaration`.
pub fn declaration_of(types: &mut Types, identifier: &At) -> Option<At> {
    let found = types.session.symbol_at(&identifier.handle());
    let symbol = types.answered(found.map(Some)).flatten()?;
    let declaration = symbol.value_declaration.clone()?;
    At::of(types, &declaration)
}

/// `ts.getCombinedNodeFlags(declaration) & ts.NodeFlags.Const` of a variable declaration.
fn is_const(declaration: &At) -> bool {
    let mut flags = declaration.table.flags(declaration.index);
    if let Some(list) = declaration
        .parent()
        .filter(|list| list.is(k::VARIABLE_DECLARATION_LIST))
    {
        flags |= list.table.flags(list.index);
        if let Some(statement) = list.parent().filter(|statement| statement.is(k::VARIABLE_STATEMENT)) {
            flags |= statement.table.flags(statement.index);
        }
    }
    flags & node_flags::CONST != 0
}

fn initializer_of(types: &mut Types, identifier: &At) -> Option<At> {
    let declaration = declaration_of(types, identifier)?;
    if declaration.is(k::VARIABLE_DECLARATION) && is_const(&declaration) {
        declaration.child("initializer")
    } else {
        None
    }
}

fn chain_parts(node: &At) -> Vec<At> {
    if node.is(k::PROPERTY_ACCESS_EXPRESSION) {
        return [node.child("name"), node.child("expression")]
            .into_iter()
            .flatten()
            .collect();
    }
    if node.is(k::CALL_EXPRESSION) {
        let passes = is_method_call(node, "from") || is_object_values(node);
        return if passes {
            node.listed("arguments")
        } else {
            node.child("expression").into_iter().collect()
        };
    }
    if UNWRAPPED.contains(&node.kind()) {
        node.child("expression").into_iter().collect()
    } else {
        Vec::new()
    }
}

/// `expressionIncludesDeleted`: some identifier of the expression, its chain or a `const` it starts from names
/// a collection with deleted items.
pub fn includes_deleted(types: &mut Types, expression: &At) -> bool {
    let mut pending = VecDeque::from([(expression.clone(), 0)]);
    while let Some((node, depth)) = pending.pop_front() {
        let identifier = node.is(k::IDENTIFIER);
        if identifier && node.text().is_some_and(|name| names_include_deleted(&name)) {
            return true;
        }
        if identifier
            && depth < MAX_DEPTH
            && let Some(initializer) = initializer_of(types, &node)
        {
            pending.push_back((initializer, depth + 1));
        }
        pending.extend(chain_parts(&node).into_iter().map(|part| (part, depth)));
    }
    false
}

fn is_method_call(node: &At, name: &str) -> bool {
    node.child("expression").is_some_and(|callee| {
        callee.is(k::PROPERTY_ACCESS_EXPRESSION)
            && callee.child("name").and_then(|name| name.text()).as_deref() == Some(name)
    })
}

fn is_object_values(node: &At) -> bool {
    let object = node.child("expression").and_then(|callee| callee.child("expression"));
    is_method_call(node, "values")
        && object.is_some_and(|object| object.is(k::IDENTIFIER) && object.text().as_deref() == Some("Object"))
}

/// `innerReceiver`: the collection that `x.values()`, `Object.values(x)` or `Array.from(x)` reads.
pub fn inner_receiver(node: &At) -> Option<At> {
    if !node.is(k::CALL_EXPRESSION) {
        return None;
    }
    if is_object_values(node) {
        return node.listed("arguments").first().map(without_parentheses);
    }
    if is_method_call(node, "values") {
        return node
            .child("expression")
            .and_then(|callee| callee.child("expression"))
            .map(|inner| without_parentheses(&inner));
    }
    let arguments = node.listed("arguments");
    if is_method_call(node, "from") && arguments.len() == 1 {
        Some(without_parentheses(&arguments[0]))
    } else {
        None
    }
}

/// `parameterSlot`: the parameter the receiver is, through `.values()`, `Object.values(...)` and `Array.from(...)`.
pub fn parameter_slot(types: &mut Types, receiver: &At) -> Option<Slot> {
    let mut node = without_parentheses(receiver);
    while let Some(inner) = inner_receiver(&node) {
        node = inner;
    }
    let declaration = if node.is(k::IDENTIFIER) {
        declaration_of(types, &node)
    } else {
        None
    }?;
    let owner = declaration.parent()?;
    if !declaration.is(k::PARAMETER) || !is_function_like(owner.kind()) {
        return None;
    }
    let position = owner
        .listed("parameters")
        .iter()
        .position(|parameter| parameter.same(&declaration))?;
    Some(Slot { owner, position })
}

fn declared_name(owner: &At) -> Option<String> {
    let named =
        owner.is(k::FUNCTION_DECLARATION) || owner.is(k::METHOD_DECLARATION) || owner.is(k::FUNCTION_EXPRESSION);
    owner
        .child("name")
        .filter(|name| named && name.is(k::IDENTIFIER))
        .and_then(|name| name.text())
}

/// `ownerName`: the function's own name, or the variable it initializes.
fn owner_name(owner: &At) -> Option<String> {
    let holder = owner
        .parent()
        .filter(|parent| parent.is(k::VARIABLE_DECLARATION))
        .and_then(|parent| parent.child("name"));
    declared_name(owner).or_else(|| {
        holder
            .filter(|name| name.is(k::IDENTIFIER))
            .and_then(|name| name.text())
    })
}

/// `namesOfOwners`.
pub fn names_of_owners(slots: &[Slot]) -> HashSet<String> {
    slots.iter().filter_map(|slot| owner_name(&slot.owner)).collect()
}

/// Calls and calls passing an including-deleted collection, by called declaration and argument place.
pub type CallSites = HashMap<NodeKey, HashMap<usize, (usize, usize)>>;

/// `recordCall`: a call of one of the named functions, counted at the declaration its signature resolves to.
pub fn record_call(types: &mut Types, names: &HashSet<String>, sites: &mut CallSites, call: &At) {
    if !callee_name(call).is_some_and(|name| names.contains(&name)) {
        return;
    }
    let Some(declaration) = types.resolved_declaration_of(&call.handle()) else {
        return;
    };
    let Some(owner) = At::of(types, &declaration) else {
        return;
    };
    let arguments = call.listed("arguments");
    let counted: Vec<bool> = arguments
        .iter()
        .map(|argument| includes_deleted(types, argument))
        .collect();
    let positions = sites.entry(key_of(&owner)).or_default();
    for (position, including) in counted.into_iter().enumerate() {
        let passes = positions.entry(position).or_default();
        passes.0 += 1;
        passes.1 += usize::from(including);
    }
}

/// `receivesIncludingDeleted`: every call passes such a collection at the slot.
pub fn receives_including_deleted(slot: &Slot, sites: &CallSites) -> bool {
    sites
        .get(&key_of(&slot.owner))
        .and_then(|positions| positions.get(&slot.position))
        .is_some_and(|(calls, including)| *calls > 0 && including == calls)
}
