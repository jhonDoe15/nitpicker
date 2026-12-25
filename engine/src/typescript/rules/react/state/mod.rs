//! The state rules: `react-no-stale-state-update` and `react-pure-state-updater`, with the `useState` and
//! `useReducer` pairs of `support/state-pairs.mts` they share.
pub mod collections;
pub mod pure_updater;
pub mod stale_update;

use crate::typescript::rules::react::{hook_name, names::unwrapped, references_of};
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::{Node, View};
use oxc_semantic::SymbolId;

const SETTER_INDEX: usize = 1;

/// `SetterPair`: the hook a setter comes from, its call, and the variable holding the state.
pub struct SetterPair<'s> {
    pub hook: &'static str,
    pub call: Node<'s>,
    pub state: Option<SymbolId>,
}

fn state_hook(scopes: &Scopes, call: Node) -> Option<&'static str> {
    match hook_name(scopes, call.node("callee")?)?.as_str() {
        "useState" => Some("useState"),
        "useReducer" => Some("useReducer"),
        _ => None,
    }
}

/// `setterPair`: the pair when the callee names the second element of an array pattern that a state hook fills.
pub fn setter_pair<'s>(scopes: &Scopes<'_, 's>, callee: Node<'s>) -> Option<SetterPair<'s>> {
    if !callee.is("Identifier") {
        return None;
    }
    let definition = defs(scopes, callee)
        .into_iter()
        .next()
        .filter(|definition| definition.kind == DefKind::Variable)?;
    let declarator = definition.node;
    let init = Some(unwrapped(declarator.node("init")?)).filter(|init| init.is("CallExpression"))?;
    let pattern = declarator.node("id").filter(|id| id.is("ArrayPattern"))?;
    let elements = pattern.list("elements");
    let hook = state_hook(scopes, init)?;
    let index = elements.iter().position(|element| *element == Some(definition.name))?;
    if index != SETTER_INDEX {
        return None;
    }
    let state = elements
        .first()
        .copied()
        .flatten()
        .filter(|element| element.is("Identifier"))
        .and_then(|element| variable_of(scopes, element));
    Some(SetterPair {
        hook,
        call: init,
        state,
    })
}

const WRAPPERS: [&str; 4] = [
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
];
const ONE_LEVEL_TARGETS: [&str; 3] = ["TSAsExpression", "TSNonNullExpression", "TSTypeAssertion"];

/// `variable.references` with the names the ESLint scope manager also counts and oxc does not: the namespace of a
/// JSX element name such as `<n:x />`, and the head of a qualified type name such as `n.x` when a type shares the
/// name.
pub fn state_references<'s>(view: &'s View, scopes: &Scopes<'_, 's>, symbol: SymbolId) -> Vec<Reference<'s>> {
    let mut found = references_of(scopes, symbol);
    let name = scopes.name(symbol).to_string();
    let typed = scopes
        .defs(symbol)
        .iter()
        .any(|definition| definition.kind == DefKind::Type);
    for node in view.nodes() {
        let head = match node.kind() {
            "JSXNamespacedName"
                if node
                    .parent()
                    .is_some_and(|parent| parent.is("JSXOpeningElement") && parent.node("name") == Some(node)) =>
            {
                node.node("namespace")
            }
            "TSQualifiedName" if typed && !node.parent().is_some_and(|parent| parent.is("TSQualifiedName")) => {
                let mut left = node.node("left");
                while let Some(qualified) = left.filter(|left| left.is("TSQualifiedName")) {
                    left = qualified.node("left");
                }
                left.filter(|left| left.is("Identifier"))
            }
            _ => None,
        };
        let Some(head) = head.filter(|head| head.name().as_deref() == Some(name.as_str())) else {
            continue;
        };
        if found.iter().any(|reference| reference.identifier == head)
            || scopes.find_by_name(&name, head) != Some(symbol)
        {
            continue;
        }
        found.push(Reference {
            identifier: head,
            read: true,
            write: false,
            as_type: true,
        });
    }
    found.sort_by_key(|reference| reference.identifier.start());
    found
}

/// `reference.isWrite()` as the ESLint scope manager decides it: an assignment or update target under more than one
/// `as`, `!` or `<T>`, or under `satisfies`, is not a write there.
pub fn is_write(reference: &Reference) -> bool {
    if !reference.write {
        return false;
    }
    let mut top = reference.identifier;
    let mut wrappers = Vec::new();
    while let Some(parent) = top.parent().filter(|parent| WRAPPERS.contains(&parent.kind())) {
        wrappers.push(parent.kind());
        top = parent;
    }
    let Some(holder) = top.parent() else { return true };
    let is_target =
        (holder.is("AssignmentExpression") && holder.node("left") == Some(top)) || holder.is("UpdateExpression");
    !is_target || wrappers.is_empty() || (wrappers.len() == 1 && ONE_LEVEL_TARGETS.contains(&wrappers[0]))
}
