//! The questions the rule asks about a catch clause, a logger call and the caught value, in the order of the JS rule.
use super::super::caught_variables::variable_ranges;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::{BTreeSet, HashMap, HashSet};

pub const ERROR_FIELD: &str = "err-field";
const LOG_METHODS: [&str; 6] = ["trace", "debug", "info", "warn", "error", "fatal"];

/// One catch clause's state. The reference positions of the variables are collected as the variables are added, so each
/// question about a node is a lookup, not a rescan of every reference.
pub struct Catch<'v> {
    variables: BTreeSet<(u32, u32)>,
    caught: HashSet<u32>,
    pub initializers: HashMap<String, Node<'v>>,
}

impl Catch<'_> {
    pub fn new(scopes: &Scopes, declared: &[SymbolId]) -> Self {
        let mut state = Catch {
            variables: BTreeSet::new(),
            caught: HashSet::new(),
            initializers: HashMap::new(),
        };
        state.add_variables(scopes, declared);
        state.add_caught(scopes, declared);
        state
    }

    pub fn add_variables(&mut self, scopes: &Scopes, symbols: &[SymbolId]) {
        self.variables.extend(variable_ranges(scopes, symbols));
    }

    pub fn add_caught(&mut self, scopes: &Scopes, symbols: &[SymbolId]) {
        self.caught.extend(
            symbols
                .iter()
                .flat_map(|symbol| scopes.references(*symbol))
                .map(|reference| reference.identifier.start()),
        );
    }

    pub fn references_caught(&self, node: Node) -> bool {
        // Identifier ranges never overlap, so the first one at or after the node start has the smallest end.
        self.variables
            .range((node.start(), 0)..)
            .next()
            .is_some_and(|(_, end)| *end <= node.end())
    }
}

pub fn is_logger_call(call: Node) -> bool {
    call.node("callee").is_some_and(|callee| {
        callee.is("MemberExpression")
            && !callee.flag("computed")
            && callee.node("property").is_some_and(|property| {
                property.is("Identifier") && property.name().is_some_and(|name| LOG_METHODS.contains(&name.as_ref()))
            })
    })
}

fn unwrap(node: Option<Node>) -> Option<Node> {
    let mut current = node?;
    while matches!(
        current.kind(),
        "TSAsExpression" | "TSNonNullExpression" | "TSSatisfiesExpression"
    ) {
        match current.node("expression") {
            Some(inner) => current = inner,
            None => return None,
        }
    }
    Some(current)
}

pub fn is_caught_value(node: Option<Node>, state: &Catch) -> bool {
    unwrap(node)
        .filter(|inner| inner.is("Identifier"))
        .is_some_and(|inner| state.caught.contains(&inner.start()))
}

pub fn has_caught_argument(call: Node, state: &Catch) -> bool {
    call.nodes("arguments").into_iter().any(|argument| {
        is_caught_value(Some(argument), state)
            || (argument.is("ObjectExpression")
                && argument
                    .nodes("properties")
                    .into_iter()
                    .any(|property| property.is("Property") && is_caught_value(property.node("value"), state)))
    })
}

fn error_property(object: Option<Node>) -> Option<Node> {
    let object = object.filter(|object| object.is("ObjectExpression"))?;
    object.nodes("properties").into_iter().find(|property| {
        property.is("Property")
            && !property.flag("computed")
            && property.node("key").is_some_and(|key| {
                (key.is("Identifier") && key.name().as_deref() == Some("err"))
                    || (key.is("Literal") && is_string(key) && key.text("value").as_deref() == Some("err"))
            })
    })
}

fn is_string(literal: Node) -> bool {
    literal.text("value").is_some() && literal.text("raw").is_some_and(|raw| raw.starts_with(['"', '\'']))
}

fn has_message_argument(call: Node) -> bool {
    call.nodes("arguments")
        .last()
        .is_some_and(|last| (last.is("Literal") && is_string(*last)) || last.is("TemplateLiteral"))
}

pub fn follow<'v>(first: Option<Node<'v>>, initializers: &HashMap<String, Node<'v>>) -> Option<Node<'v>> {
    let mut visited = HashSet::new();
    let mut current = first;
    loop {
        let node = current?;
        let Some(name) = node.name().filter(|_| node.is("Identifier")) else {
            return Some(node);
        };
        if !visited.insert(name.to_string()) {
            return Some(node);
        }
        current = initializers.get(name.as_ref()).copied();
    }
}

pub fn has_error_field(call: Node, state: &Catch) -> bool {
    let arguments = call.nodes("arguments");
    let fields = follow(arguments.first().copied(), &state.initializers);
    let Some(property) = error_property(fields) else {
        return false;
    };
    let Some(value) = property.node("value") else {
        return false;
    };
    !value.is("MemberExpression")
        && state.references_caught(value)
        && arguments.len() == 2
        && has_message_argument(call)
}
