//! `react-x/no-unstable-context-value` and `react-x/no-unstable-default-props`: values a component constructs on
//! every render and hands to a context provider or gives a prop as its default. The compiler settings that turn
//! them off stay with the preset, which runs the ESLint rules when they are set. The context message keeps the period
//! the preset's hint adds after the template's closing placeholder.
use super::super::attributes::element_full_type;
use super::super::render::components::{components, hint, is_hook_call};
use super::enclosing_function;
use super::object_type::{Construction, Kind, object_type, readable_kind};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

pub const CONTEXT_VALUE: &str = "react-x/no-unstable-context-value";
pub const DEFAULT_PROPS: &str = "react-x/no-unstable-default-props";

/// The condition a report from a provider named as a context holds under: React 19 or later.
const FROM_REACT_19: (&str, &str) = ("react-major-at-least", "19");

/// `resolveObjectType`, not counting a hook call.
fn construction<'v>(scopes: &Scopes<'_, 'v>, node: Option<Node<'v>>) -> Option<Construction<'v>> {
    object_type(scopes, node, 0).filter(|found| !is_hook_call(found.node))
}

/// The provider's `value` construction, and whether the provider counts only from React 19 on.
fn provided<'v>(scopes: &Scopes<'_, 'v>, opening: Node<'v>) -> Option<(Construction<'v>, bool)> {
    let full = element_full_type(opening.parent()?)?;
    let own = full.rsplit('.').next()?;
    let from_19 = own != "Provider";
    if from_19 && !(own.ends_with("Context") || own.ends_with("CONTEXT")) {
        return None;
    }
    let attribute = opening.nodes("attributes").into_iter().find(|attribute| {
        attribute.is("JSXAttribute")
            && attribute
                .node("name")
                .is_some_and(|name| name.is("JSXIdentifier") && name.name().as_deref() == Some("value"))
    })?;
    let value = attribute
        .node("value")
        .filter(|value| value.is("JSXExpressionContainer"))?;
    Some((construction(scopes, value.node("expression"))?, from_19))
}

pub fn context_value(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let mut found: Vec<(Node, Construction, bool)> = Vec::new();
    for opening in view.nodes().filter(|node| node.is("JSXOpeningElement")) {
        let Some(function) = enclosing_function(opening) else {
            continue;
        };
        if let Some((construction, from_19)) = provided(scopes, opening) {
            found.push((function, construction, from_19));
        }
    }
    if found.is_empty() {
        return;
    }
    let renders = components(context, hint::DEFAULT);
    for (_, construction, from_19) in found.into_iter().filter(|(function, _, _)| renders.contains(function)) {
        let suggestion = if construction.kind == Kind::Function {
            "Consider wrapping it in a useCallback hook."
        } else {
            "Consider wrapping it in a useMemo hook."
        };
        let message = format!(
            "A/an '{}' passed as the value prop to the context provider should not be constructed. It will change on every render. {suggestion}.",
            readable_kind(construction.node)
        );
        let conditions = if from_19 {
            vec![(FROM_REACT_19.0.to_string(), FROM_REACT_19.1.to_string())]
        } else {
            Vec::new()
        };
        context.report_when(
            CONTEXT_VALUE,
            construction.node.start(),
            Some(construction.node.end()),
            message,
            conditions,
        );
    }
}

/// The properties a component's first parameter destructures, directly or by a declarator in its own body.
fn destructured<'v>(view_declarators: &[Node<'v>], component: Node<'v>) -> Vec<Node<'v>> {
    let Some(props) = component.nodes("params").first().copied() else {
        return Vec::new();
    };
    if props.is("ObjectPattern") {
        return props.nodes("properties");
    }
    let Some(name) = props.name().filter(|_| props.is("Identifier")) else {
        return Vec::new();
    };
    view_declarators
        .iter()
        .filter(|declarator| enclosing_function(**declarator) == Some(component))
        .filter(|declarator| declarator.node("init").and_then(|init| init.name()).as_deref() == Some(name.as_ref()))
        .flat_map(|declarator| {
            declarator
                .node("id")
                .map(|id| id.nodes("properties"))
                .unwrap_or_default()
        })
        .collect()
}

pub fn default_props(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let declarators: Vec<Node> = view
        .nodes()
        .filter(|node| {
            node.is("VariableDeclarator")
                && node.node("id").is_some_and(|id| id.is("ObjectPattern"))
                && node.node("init").is_some_and(|init| init.is("Identifier"))
        })
        .collect();
    for component in components(context, hint::DEFAULT) {
        for property in destructured(&declarators, component) {
            let Some(value) = property
                .node("value")
                .filter(|value| property.is("Property") && value.is("AssignmentPattern"))
            else {
                continue;
            };
            let Some(right) = value.node("right") else { continue };
            if construction(scopes, Some(value)).is_none() {
                continue;
            }
            let kind = readable_kind(right);
            let message = format!(
                "A/an '{kind}' as default prop. This could lead to potential infinite render loop in React. Use a variable instead of '{kind}'."
            );
            context.report_range(DEFAULT_PROPS, right.start(), Some(right.end()), message);
        }
    }
}
