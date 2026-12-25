//! Our own React rules (effects, state, keys, styling, rendering) on the shared parse. Shared here:
//! `react-effects.mts` (which hook a call names, effect callbacks, enclosing functions).
mod colors;
pub mod effects;
pub mod forms;
pub mod handles;
mod hook_values;
mod hydration;
mod i18n;
mod ids;
mod jsx;
pub mod memo_props;
pub mod module_values;
pub mod mutations;
pub mod names;
mod props;
mod purity;
mod render;
mod responses;
pub mod state;
pub mod stores;
mod styling;
pub mod variable_scope;

use super::Rule;
pub use crate::typescript::rules::support::nodes::{enclosing_function, is_function};

use crate::typescript::rules::loop_repeats::names::pattern_names;
use crate::typescript::rules::security_values::{defs, variable_of};
use crate::typescript::rules::support::scope::{Def, DefKind, Reference, Scopes};
use crate::typescript::rules::support::view::{Node, Value};
use oxc_semantic::SymbolId;

const EFFECT_HOOKS: [&str; 2] = ["useEffect", "useLayoutEffect"];
const REACT_PACKAGE: &str = "react";
const REACT_NAMESPACE: &str = "React";

/// The React rules listed here instead of the shared lists: they read the ESTree-shaped view.
pub const RULES: &[(&str, Rule)] = &[
    ("no-runtime-exclusive-props-check", props::exclusive_check::check),
    ("react-i18next-escape-value", i18n::escape_value::check),
    ("react-no-direct-dom", render::dom::check),
    ("react-no-hardcoded-colors", colors::check),
    ("react-no-eager-initial-value", render::eager_initial::check),
    ("react-no-hydration-mismatch", hydration::mismatch::check),
    ("react-no-literal-id-in-list-component", ids::literal_id::check),
    ("react-no-out-of-order-response", responses::check),
    ("react-no-random-key", render::random_key::check),
    ("react-no-render-side-effect", render::side_effect::check),
    ("react-no-stale-state-update", state::stale_update::check),
    ("react-no-uncached-use-promise", purity::uncached_promise::check),
    ("react-no-unstable-hook-dependency", hook_values::check),
    ("react-no-unstable-memo-props", memo_props::unstable_props::check),
    ("react-no-unstable-selector-result", stores::selector_result::check),
    ("react-no-unstable-store-subscribe", stores::store_subscribe::check),
    ("react-pure-state-updater", state::pure_updater::check),
    ("react-single-styling-approach", styling::check),
];

/// `nameOf`.
pub fn name_of(node: Option<Node>) -> Option<String> {
    node.and_then(|node| node.text("name")).map(|name| name.into_owned())
}

/// `x` of `object.x`: a member name, not a variable.
pub fn is_property_name(identifier: Node) -> bool {
    identifier.parent().is_some_and(|parent| {
        let member = parent.is("MemberExpression") && parent.node("property") == Some(identifier);
        let key = parent.is("Property") && !parent.flag("shorthand") && parent.node("key") == Some(identifier);
        (member || key) && !parent.flag("computed")
    })
}

/// A string literal's text.
pub fn string_of(node: Node) -> Option<String> {
    let value = node.get("value");
    if !node.is("Literal") || !matches!(value, Value::Text(..)) {
        return None;
    }
    node.view.text(value).map(|text| text.into_owned())
}

/// `memberName` of test-code-analysis: a plain property name, or the string a computed literal key holds.
pub fn member_name(member: Node) -> Option<String> {
    if !member.is("MemberExpression") {
        return None;
    }
    let property = member.node("property")?;
    if !member.flag("computed") {
        return if property.is("Identifier") {
            name_of(Some(property))
        } else {
            None
        };
    }
    string_of(property)
}

/// `findVariable(...)?.defs`, in ESLint's order, or nothing when the name has no variable.
pub fn defs_of<'s>(scopes: &Scopes<'_, 's>, identifier: Node<'s>) -> Option<Vec<Def<'s>>> {
    variable_of(scopes, identifier).map(|_| defs(scopes, identifier))
}

/// `importDefinition`: the first import binding of the variable, when it imports from `react`.
fn react_import<'s>(definitions: &[Def<'s>]) -> Option<Node<'s>> {
    let definition = definitions
        .iter()
        .find(|definition| definition.kind == DefKind::ImportBinding)?;
    let declaration = definition
        .node
        .parent()
        .filter(|parent| parent.is("ImportDeclaration"))?;
    let source = declaration.node("source").and_then(string_of);
    (source.as_deref() == Some(REACT_PACKAGE)).then_some(definition.node)
}

fn is_namespace(scopes: &Scopes, identifier: Node) -> bool {
    match defs_of(scopes, identifier).filter(|definitions| !definitions.is_empty()) {
        None => identifier.name().as_deref() == Some(REACT_NAMESPACE),
        Some(definitions) => react_import(&definitions).is_some_and(|node| !node.is("ImportSpecifier")),
    }
}

/// `hookName`: the React hook a callee names, through a `react` import, a `React.` namespace or an unbound name.
pub fn hook_name(scopes: &Scopes, callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        let Some(definitions) = defs_of(scopes, callee).filter(|definitions| !definitions.is_empty()) else {
            return name_of(Some(callee));
        };
        let node = react_import(&definitions).filter(|node| node.is("ImportSpecifier"))?;
        return name_of(node.node("imported"));
    }
    let object = callee
        .node("object")
        .filter(|object| callee.is("MemberExpression") && object.is("Identifier"))?;
    if is_namespace(scopes, object) {
        member_name(callee)
    } else {
        None
    }
}

/// `isEffectCallback`: a function passed first to `useEffect` or `useLayoutEffect`.
pub fn is_effect_callback(scopes: &Scopes, node: Node) -> bool {
    if !is_function(node) {
        return false;
    }
    let Some(call) = node.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    if call.list("arguments").first().copied().flatten() != Some(node) {
        return false;
    }
    call.node("callee")
        .and_then(|callee| hook_name(scopes, callee))
        .is_some_and(|name| EFFECT_HOOKS.contains(&name.as_str()))
}

/// The second argument of a hook call is `[]`.
pub fn runs_once(call: Node) -> bool {
    call.list("arguments")
        .get(1)
        .copied()
        .flatten()
        .is_some_and(|dependencies| dependencies.is("ArrayExpression") && dependencies.list("elements").is_empty())
}

/// `constFunctionOf`: the function a definition declares, by `function` or as the initializer of a `const` name.
pub fn const_function_of<'s>(definition: &Def<'s>) -> Option<Node<'s>> {
    if definition.kind == DefKind::FunctionName {
        return Some(definition.node).filter(|node| is_function(*node));
    }
    let is_const = definition.kind == DefKind::Variable
        && definition
            .node
            .parent()
            .and_then(|declaration| declaration.text("kind"))
            .as_deref()
            == Some("const");
    let init = definition.node.node("init").filter(|_| is_const)?;
    let named = definition.node.node("id").is_some_and(|id| id.is("Identifier"));
    (named && is_function(init)).then_some(init)
}

/// The nodes under `root` (itself included) that are not inside a function nested in it, parents first.
pub fn own_nodes(root: Node) -> Vec<Node> {
    let mut found = Vec::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        found.push(node);
        if node == root || !is_function(node) {
            pending.extend(node.children().into_iter().rev());
        }
    }
    found
}

/// The `catch` clause whose parameter oxc merged the variable with (a `var` of the same name in the clause's body),
/// when the node is in that clause's body: ESLint binds the name there to the parameter.
pub fn catching_clause<'s>(scopes: &Scopes<'_, 's>, symbol: SymbolId, node: Node<'s>) -> Option<Node<'s>> {
    scopes
        .defs(symbol)
        .into_iter()
        .filter(|definition| definition.kind == DefKind::CatchClause)
        .map(|definition| definition.node)
        .find(|clause| clause.is("CatchClause") && clause.node("body").is_some_and(|body| body.contains(node)))
}

/// `variable.references` of a declared (not caught) variable as ESLint lists them: type predicates name the variable too, and the uses inside a
/// `catch` clause that declares the name belong to its parameter.
pub fn references_of<'s>(scopes: &Scopes<'_, 's>, symbol: SymbolId) -> Vec<Reference<'s>> {
    let name = scopes.name(symbol).to_string();
    scopes
        .references_with_types(symbol)
        .into_iter()
        .filter(|reference| {
            catching_clause(scopes, symbol, reference.identifier).is_none()
                && !in_shadowing_catch(scopes, symbol, &name, reference.identifier)
        })
        .collect()
}

/// The node is in the body of a `catch` clause whose parameter declares the name of a variable declared outside
/// it: a `var` of that name there joins the outer variable in oxc, but ESLint binds it to the parameter.
fn in_shadowing_catch(scopes: &Scopes, symbol: SymbolId, name: &str, node: Node) -> bool {
    node.ancestors()
        .filter(|ancestor| ancestor.is("CatchClause"))
        .any(|clause| {
            let Some(body) = clause.node("body").filter(|body| body.contains(node)) else {
                return false;
            };
            pattern_names(clause.node("param")).iter().any(|bound| bound == name)
                && scopes
                    .defs(symbol)
                    .iter()
                    .any(|definition| !body.contains(definition.name))
        })
}
