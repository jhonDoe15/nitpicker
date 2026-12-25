//! `initial-state.mts`: a state or memo initial value that reads a browser value and is rendered.
use super::browser_tests::Browser;
use crate::typescript::rules::react::effects::declared_variables;
use crate::typescript::rules::react::names::enclosing_component;
use crate::typescript::rules::react::{is_function, name_of, own_nodes, references_of};
use crate::typescript::rules::support::view::Node;

const LAZY_ONLY: &str = "useMemo";

/// A browser-dependent initial value: the initializer argument and the name it is bound to.
pub struct BrowserInitialValue<'s> {
    pub initializer: Node<'s>,
    pub name: String,
}

/// `inComponentRender`: the nearest function around the node is the component itself.
pub fn in_component_render(node: Node) -> bool {
    enclosing_component(node)
        .is_some_and(|(component, _)| node.ancestors().find(|ancestor| is_function(*ancestor)) == Some(component))
}

/// `suppressed`: inside an element that sets `suppressHydrationWarning`.
pub fn suppressed(node: Node) -> bool {
    node.ancestors()
        .filter(|ancestor| ancestor.is("JSXElement"))
        .any(|element| {
            let attributes = element
                .node("openingElement")
                .map(|opening| opening.nodes("attributes"))
                .unwrap_or_default();
            attributes.into_iter().any(|attribute| {
                attribute.is("JSXAttribute")
                    && attribute.node("name").and_then(|name| name.name()).as_deref()
                        == Some("suppressHydrationWarning")
            })
        })
}

fn state_binding<'s>(call: Node<'s>, hook: &str) -> Option<Node<'s>> {
    let declarator = call.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    let id = declarator.node("id")?;
    let target = if hook == LAZY_ONLY {
        Some(id)
    } else {
        id.list("elements")
            .first()
            .copied()
            .flatten()
            .filter(|_| id.is("ArrayPattern"))
    };
    target.filter(|target| target.is("Identifier"))
}

fn intrinsic_attribute(attribute: Node) -> bool {
    let Some(element) = attribute.parent() else {
        return false;
    };
    let name = attribute
        .node("name")
        .filter(|name| name.is("JSXIdentifier"))
        .and_then(|name| name_of(Some(name)))
        .unwrap_or_default();
    let tag = element
        .node("name")
        .filter(|tag| tag.is("JSXIdentifier"))
        .and_then(|tag| name_of(Some(tag)));
    tag.is_some_and(|tag| tag.starts_with(|first: char| first.is_ascii_lowercase()))
        && !(name.starts_with("on") && name[2..].starts_with(|next: char| next.is_ascii_uppercase()))
        && name != "key"
        && name != "ref"
}

fn in_markup(identifier: Node) -> bool {
    let container = identifier
        .ancestors()
        .find(|ancestor| ancestor.is("JSXExpressionContainer"));
    let Some(holder) = container.and_then(|container| container.parent()) else {
        return false;
    };
    holder.is("JSXElement") || holder.is("JSXFragment") || (holder.is("JSXAttribute") && intrinsic_attribute(holder))
}

fn rendered_reference(identifier: Node, function: Node) -> bool {
    identifier.ancestors().find(|ancestor| is_function(*ancestor)) == Some(function)
        && in_markup(identifier)
        && !suppressed(identifier)
}

fn returns(node: Node) -> bool {
    own_nodes(node).into_iter().any(|each| each.is("ReturnStatement"))
}

fn deciding_parts<'s>(initializer: Node<'s>) -> Vec<Node<'s>> {
    if !is_function(initializer) {
        return vec![initializer];
    }
    let Some(body) = initializer.node("body") else {
        return Vec::new();
    };
    if !body.is("BlockStatement") {
        return vec![body];
    }
    own_nodes(body)
        .into_iter()
        .flat_map(|node| match node.kind() {
            "ReturnStatement" => node.node("argument").into_iter().collect(),
            "IfStatement" if node.node("consequent").is_some_and(returns) => node.node("test").into_iter().collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// `browserInitialValue`.
pub fn browser_initial_value<'s>(browser: &Browser<'_, '_, 's>, call: Node<'s>) -> Option<BrowserInitialValue<'s>> {
    let callee = call.node("callee")?;
    let hook = if callee.is("Identifier") {
        name_of(Some(callee))
    } else if callee.is("MemberExpression") && !callee.flag("computed") {
        name_of(callee.node("property"))
    } else {
        None
    }
    .unwrap_or_default();
    let initializer = call.list("arguments").first().copied().flatten()?;
    let candidate = (hook == "useState" || hook == LAZY_ONLY)
        && !(hook == LAZY_ONLY && !is_function(initializer))
        && in_component_render(call);
    let binding = state_binding(call, &hook).filter(|_| candidate)?;
    if !deciding_parts(initializer)
        .into_iter()
        .any(|part| browser.tests_browser(part))
    {
        return None;
    }
    let name = name_of(Some(binding))?;
    let function = enclosing_component(binding)?.0;
    let declarator = call.parent()?;
    let rendered = declared_variables(browser.scopes, declarator)
        .into_iter()
        .filter(|symbol| browser.scopes.name(*symbol) == name)
        .any(|symbol| {
            references_of(browser.scopes, symbol)
                .iter()
                .any(|reference| rendered_reference(reference.identifier, function))
        });
    rendered.then_some(BrowserInitialValue { initializer, name })
}
