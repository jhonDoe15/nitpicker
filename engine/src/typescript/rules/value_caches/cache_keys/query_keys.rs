//! `query-key-inputs.mts`: the inputs a `queryFn` reads that its `queryKey` leaves out.
use super::scope_names::{identifiers_in, is_auth_name, is_callee_use, reached_variables, within_function};
use crate::typescript::rules::security_values::{static_key, variable_of};
use crate::typescript::rules::support::nodes::{is_called, is_function};
use crate::typescript::rules::support::scope::{DefKind, Scopes};
use crate::typescript::rules::support::view::Node;
use oxc_semantic::SymbolId;
use std::collections::HashSet;

const STABLE_HOOKS: &[&str] = &[
    "useRef",
    "useCallback",
    "useQueryClient",
    "useDispatch",
    "useStore",
    "useTranslation",
    "useNavigate",
];
const CONTINUATIONS: &[&str] = &["then", "catch", "finally"];

pub struct QueryParts<'v> {
    pub key: Node<'v>,
    pub query_fn: Node<'v>,
}

fn query_module(source: &str) -> bool {
    if source == "react-query" {
        return true;
    }
    let Some(rest) = source.strip_prefix("@tanstack/") else {
        return false;
    };
    rest.strip_suffix("query")
        .is_some_and(|head| head.bytes().all(|byte| byte.is_ascii_lowercase() || byte == b'-'))
}

/// `importsQueryLibrary`.
pub fn imports_query_library(program: Node) -> bool {
    program.nodes("body").into_iter().any(|statement| {
        statement.is("ImportDeclaration")
            && statement
                .node("source")
                .and_then(|source| source.text("value"))
                .is_some_and(|source| query_module(&source))
    })
}

/// `queryParts`.
pub fn query_parts(object: Node) -> Option<QueryParts> {
    let mut properties: Vec<(String, Node)> = Vec::new();
    for property in object.nodes("properties") {
        if property.is("SpreadElement") {
            return None;
        }
        if let (Some(name), Some(value)) = (static_key(property), property.node("value")) {
            properties.retain(|(known, _)| *known != name);
            properties.push((name, value));
        }
    }
    let find = |wanted: &str| {
        properties
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| *value)
    };
    let key = find("queryKey").filter(|key| key.is("ArrayExpression"))?;
    let query_fn = find("queryFn").filter(|query_fn| is_function(*query_fn) && !query_fn.is("FunctionDeclaration"))?;
    Some(QueryParts { key, query_fn })
}

fn initializer<'v>(scopes: &Scopes<'_, 'v>, symbol: SymbolId) -> Option<Node<'v>> {
    let defs = scopes.defs(symbol);
    let definition = defs.first()?;
    if !definition.node.is("VariableDeclarator") {
        return None;
    }
    definition.node.node("init")
}

fn is_continuation(identifier: Node) -> bool {
    let Some(call) = identifier.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    let named = call
        .node("callee")
        .filter(|callee| callee.is("MemberExpression"))
        .and_then(|callee| callee.node("property"))
        .and_then(|property| property.name())
        .unwrap_or_default();
    call.nodes("arguments").contains(&identifier) && CONTINUATIONS.contains(&named.as_ref())
}

fn is_ignored(scopes: &Scopes, symbol: SymbolId, uses: &[Node]) -> bool {
    let defs = scopes.defs(symbol);
    let name = scopes.name(symbol);
    let Some(first) = defs.first() else { return true };
    matches!(first.kind, DefKind::ImportBinding | DefKind::FunctionName)
        || defs.len() > 1
        || name == "queryClient"
        || is_auth_name(name)
        || uses.iter().all(|use_| is_called(*use_) || is_continuation(*use_))
}

fn is_stable_init(scopes: &Scopes, symbol: SymbolId, init: Node, uses: &[Node]) -> bool {
    if init.is("Literal") || is_function(init) {
        return true;
    }
    if !init.is("CallExpression") {
        return false;
    }
    let callee = init.node("callee");
    if let Some(callee) = callee.filter(|callee| callee.is("Identifier")) {
        if callee.name().is_some_and(|hook| STABLE_HOOKS.contains(&hook.as_ref())) {
            return true;
        }
    }
    scopes
        .defs(symbol)
        .first()
        .is_some_and(|definition| definition.name.is("Identifier"))
        && uses.iter().all(|use_| is_callee_use(*use_))
}

fn is_input(scopes: &Scopes, symbol: SymbolId, uses: &[Node]) -> bool {
    if is_ignored(scopes, symbol, uses) {
        return false;
    }
    match initializer(scopes, symbol) {
        None => true,
        Some(init) => !is_stable_init(scopes, symbol, init, uses),
    }
}

/// `missingQueryInputs`: the names of the outer variables the `queryFn` reads and the key does not name.
pub fn missing_query_inputs<'v>(scopes: &Scopes<'_, 'v>, parts: &QueryParts<'v>, within: Node<'v>) -> Vec<String> {
    let mut in_key: HashSet<SymbolId> = identifiers_in(parts.key)
        .into_iter()
        .filter_map(|identifier| variable_of(scopes, identifier))
        .collect();
    in_key.extend(
        reached_variables(scopes, parts.key, within)
            .into_iter()
            .map(|(symbol, _)| symbol),
    );
    let mut uses: Vec<(SymbolId, Vec<Node>)> = Vec::new();
    for identifier in identifiers_in(parts.query_fn) {
        let Some(symbol) = variable_of(scopes, identifier) else {
            continue;
        };
        if within_function(scopes, parts.query_fn, symbol) || !within_function(scopes, within, symbol) {
            continue;
        }
        match uses.iter_mut().find(|(known, _)| *known == symbol) {
            Some((_, found)) => found.push(identifier),
            None => uses.push((symbol, vec![identifier])),
        }
    }
    uses.into_iter()
        .filter(|(symbol, found)| !in_key.contains(symbol) && is_input(scopes, *symbol, found))
        .map(|(symbol, _)| scopes.name(symbol).to_string())
        .collect()
}
