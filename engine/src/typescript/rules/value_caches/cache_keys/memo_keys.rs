//! `memo-key-inputs.mts`: the parameters a cached value depends on that its cache key leaves out.
use super::entries::changed::{Inputs, is_changed_entry, is_computed};
use super::entries::stores::{Store, receiver_text, stores_under};
use super::memo_calls::{is_cleared_in_file, member_root, outlives_call, returns_cached};
use super::scope_names::{is_auth_name, is_callee_use, reached_variables};
use crate::typescript::rules::security_values::unwrapped;
use crate::typescript::rules::support::nodes::enclosing_function;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::{Node, View};
use oxc_semantic::SymbolId;

const IGNORED_NAMES: &[&str] = &[
    "logger",
    "log",
    "signal",
    "abortsignal",
    "ctx",
    "context",
    "ct",
    "cancellationtoken",
];
const IGNORED_TYPES: &[&str] = &["Logger", "AbortSignal", "Context", "CancellationToken"];
const LOG_ROOTS: &[&str] = &["log", "logger", "console"];

pub struct Missing<'v> {
    pub call: Node<'v>,
    pub names: Vec<String>,
}

fn is_key_builder(node: Node) -> bool {
    let value = unwrapped(node);
    match value.kind() {
        "TemplateLiteral" => !value.nodes("expressions").is_empty(),
        "BinaryExpression" => value.text("operator").as_deref() == Some("+"),
        "CallExpression" => {
            let Some(callee) = value.node("callee").filter(|callee| callee.is("MemberExpression")) else {
                return false;
            };
            let Some(property) = callee.node("property").filter(|property| property.is("Identifier")) else {
                return false;
            };
            let (name, object) = (property.name().unwrap_or_default(), callee.node("object"));
            let joined = name == "join" && object.is_some_and(|object| object.is("ArrayExpression"));
            let stringified = name == "stringify"
                && object.is_some_and(|object| object.is("Identifier") && object.name().as_deref() == Some("JSON"));
            joined || stringified
        }
        _ => false,
    }
}

fn is_log_call(call: Node) -> bool {
    let callee = call.node("callee");
    let root = callee.map(member_root);
    let named = root
        .filter(|root| root.is("Identifier"))
        .and_then(|root| root.name())
        .is_some_and(|name| LOG_ROOTS.contains(&name.as_ref()));
    let log_property = callee
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("object"))
        .filter(|object| object.is("MemberExpression"))
        .and_then(|object| object.node("property"))
        .filter(|property| property.is("Identifier"))
        .and_then(|property| property.name())
        .is_some_and(|name| LOG_ROOTS.contains(&name.as_ref()));
    named || log_property
}

fn is_logged(identifier: Node) -> bool {
    identifier
        .ancestors()
        .any(|ancestor| ancestor.is("CallExpression") && is_log_call(ancestor))
}

fn binding_leaves<'v>(pattern: Node<'v>, found: &mut Vec<Node<'v>>) {
    match pattern.kind() {
        "Identifier" => found.push(pattern),
        "AssignmentPattern" => pattern
            .node("left")
            .into_iter()
            .for_each(|left| binding_leaves(left, found)),
        "RestElement" => pattern
            .node("argument")
            .into_iter()
            .for_each(|argument| binding_leaves(argument, found)),
        "TSParameterProperty" => pattern
            .node("parameter")
            .into_iter()
            .for_each(|inner| binding_leaves(inner, found)),
        "ArrayPattern" => pattern
            .nodes("elements")
            .into_iter()
            .for_each(|element| binding_leaves(element, found)),
        "ObjectPattern" => {
            for property in pattern.nodes("properties") {
                let inner = if property.is("Property") {
                    property.node("value")
                } else {
                    Some(property)
                };
                if let Some(inner) = inner {
                    binding_leaves(inner, found);
                }
            }
        }
        _ => {}
    }
}

fn parameter_symbols(scopes: &Scopes, function: Node) -> Vec<SymbolId> {
    let mut leaves = Vec::new();
    function
        .nodes("params")
        .into_iter()
        .for_each(|param| binding_leaves(param, &mut leaves));
    leaves
        .into_iter()
        .filter(|leaf| leaf.name().as_deref() != Some("arguments"))
        .filter_map(|leaf| scopes.variable_named(leaf))
        .collect()
}

fn has_word(text: &str) -> bool {
    let bytes = text.as_bytes();
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    IGNORED_TYPES.iter().any(|name| {
        text.match_indices(name).any(|(at, _)| {
            let before = at == 0 || !word(bytes[at - 1]);
            let after = at + name.len() >= bytes.len() || !word(bytes[at + name.len()]);
            before && after
        })
    })
}

fn ignored_parameter(scopes: &Scopes, text: &str, symbol: SymbolId) -> bool {
    let name = scopes.name(symbol);
    if IGNORED_NAMES.contains(&name.to_ascii_lowercase().as_str()) || is_auth_name(name) {
        return true;
    }
    scopes.defs(symbol).iter().any(|definition| {
        definition.name.node("typeAnnotation").is_some_and(|annotation| {
            text.get(annotation.start() as usize..annotation.end() as usize)
                .is_some_and(has_word)
        })
    })
}

struct Cache<'c, 'a, 'v> {
    scopes: &'c Scopes<'a, 'v>,
    view: &'c View,
    text: &'c str,
    function: Node<'v>,
    parameters: Vec<SymbolId>,
}

impl<'v> Cache<'_, '_, 'v> {
    /// `isItemOfEntry`: the store changes the entry, or makes the first one with the item that another store adds.
    fn is_item_of_entry(&self, store: &Store<'v>, stores: &[Store<'v>], inputs: Inputs) -> bool {
        let changes = |store: &Store<'v>| is_changed_entry(self.scopes, self.function, store, inputs);
        let receiver = receiver_text(self.text, store.setter);
        let mut others = stores
            .iter()
            .filter(|other| other.setter != store.setter && receiver_text(self.text, other.setter) == receiver);
        changes(store) || (!is_computed(self.scopes, self.function, inputs, store.value) && others.any(changes))
    }

    fn missing_for(&self, store: &Store<'v>, stores: &[Store<'v>]) -> Option<Missing<'v>> {
        if !outlives_call(self.scopes, self.function, store.setter)
            || !returns_cached(self.scopes, self.function, &store.readers)
        {
            return None;
        }
        let reached = |node: &Node<'v>| reached_variables(self.scopes, *node, self.function);
        let key_inputs: Vec<SymbolId> = store.keys.iter().flat_map(reached).map(|(input, _)| input).collect();
        let missing: Vec<SymbolId> = reached(&store.value)
            .into_iter()
            .filter(|(input, _)| self.parameters.contains(input) && !key_inputs.contains(input))
            .filter(|(input, _)| !ignored_parameter(self.scopes, self.text, *input))
            .filter(|(_, uses)| uses.iter().any(|use_| !(is_callee_use(*use_) || is_logged(*use_))))
            .map(|(input, _)| input)
            .collect();
        let silent = missing.is_empty()
            || receiver_text(self.text, store.setter)
                .is_some_and(|receiver| is_cleared_in_file(self.view, self.text, receiver))
            || self.is_item_of_entry(
                store,
                stores,
                Inputs {
                    missing: &missing,
                    in_key: &key_inputs,
                },
            );
        let names = missing
            .iter()
            .map(|input| self.scopes.name(*input).to_string())
            .collect();
        (!silent).then_some(Missing {
            call: store.setter,
            names,
        })
    }
}

/// `missingInputs`.
pub fn missing_inputs<'v>(scopes: &Scopes<'_, 'v>, view: &View, text: &str, declarator: Node<'v>) -> Vec<Missing<'v>> {
    let const_declaration = declarator
        .parent()
        .is_some_and(|declaration| declaration.text("kind").as_deref() == Some("const"));
    let id = declarator.node("id").filter(|id| id.is("Identifier"));
    let init = declarator.node("init");
    let (Some(id), Some(init), true) = (id, init, const_declaration) else {
        return Vec::new();
    };
    let Some(function) = enclosing_function(declarator) else {
        return Vec::new();
    };
    let Some(symbol) = scopes.variable_named(id) else {
        return Vec::new();
    };
    if !is_key_builder(init) {
        return Vec::new();
    }
    let cache = Cache {
        scopes,
        view,
        text,
        function,
        parameters: parameter_symbols(scopes, function),
    };
    let stores = stores_under(scopes, text, symbol);
    stores
        .iter()
        .filter_map(|store| cache.missing_for(store, &stores))
        .collect()
}
