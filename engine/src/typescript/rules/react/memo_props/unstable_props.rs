//! `react-no-unstable-memo-props`: the rule.
use super::render_values::{UnstableKind, render_functions_of, unstable_kind_of};
use crate::typescript::rules::Context;
use crate::typescript::rules::react::module_values::{Resolved, Shape, callee_binding, facts_of, module_value_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::sync::{Arc, LazyLock};

const RULE: &str = "react-no-unstable-memo-props";
const WITHOUT_COMPILER: &str = "without-react-compiler";
const SKIPPED_PROPS: [&str; 4] = ["", "key", "ref", "children"];
const BODY_ADVICE: &str = "Pass values that stay the same between renders.";
const LIST_ADVICE: &str = "Hooks cannot be called in a list callback: pass the item and a handler that stays the same between renders and let the row build the rest, or move the row into its own component that builds these values with the hooks named above.";
const JS_SPACE: &str =
    r"[\t\n\x0B\x0C\r \u{a0}\u{1680}\u{2000}-\u{200a}\u{2028}\u{2029}\u{202f}\u{205f}\u{3000}\u{feff}]";

static HOOK_CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?-u:\b)use(?:[A-Z][A-Za-z0-9_]*)?{JS_SPACE}*(?:<[^()]*>)?\("
    ))
    .expect("pattern")
});

fn stable_form(kind: UnstableKind) -> &'static str {
    match kind {
        UnstableKind::Object => "object: move it to module level or build it with `useMemo`",
        UnstableKind::Array => "array: move it to module level or build it with `useMemo`",
        UnstableKind::EmptyArray => "array: keep the empty one at module level",
        UnstableKind::Function => "function: wrap it in `useCallback`",
        UnstableKind::Element => "element: build it with `useMemo`",
    }
}

fn has_rendered_children(element: Node) -> bool {
    element.nodes("children").into_iter().any(|child| !child.is("JSXText"))
}

fn attribute_value(attribute: Node) -> Option<Node> {
    let value = attribute.node("value")?;
    if value.is("JSXExpressionContainer") {
        return value
            .node("expression")
            .filter(|expression| !expression.is("JSXEmptyExpression"));
    }
    value.is("JSXElement").then_some(value)
}

fn own_attributes(opening: Node) -> Vec<Node> {
    let attributes = opening.nodes("attributes");
    let after = attributes
        .iter()
        .rposition(|attribute| attribute.is("JSXSpreadAttribute"))
        .map_or(0, |last| last + 1);
    attributes[after..]
        .iter()
        .copied()
        .filter(|attribute| attribute.is("JSXAttribute"))
        .collect()
}

fn unstable_props(scopes: &Scopes, opening: Node, render_functions: &[Node]) -> Vec<(String, UnstableKind)> {
    if render_functions.is_empty() {
        return Vec::new();
    }
    own_attributes(opening)
        .into_iter()
        .filter_map(|attribute| {
            let name = attribute
                .node("name")
                .filter(|name| name.is("JSXIdentifier"))
                .and_then(|name| name.name())
                .unwrap_or_default();
            let value = if SKIPPED_PROPS.contains(&name.as_ref()) {
                None
            } else {
                attribute_value(attribute)
            }?;
            Some((name.into_owned(), unstable_kind_of(scopes, value, render_functions)?))
        })
        .collect()
}

fn is_memo_component(
    scopes: &Scopes,
    facts: &Arc<crate::typescript::rules::react::module_values::Facts>,
    name: Node,
) -> bool {
    let Some(Resolved::Value {
        facts,
        shape: Shape::Call { callee, argument_count },
    }) = module_value_of(scopes, facts, name)
    else {
        return false;
    };
    callee_binding(&facts, &callee).is_some_and(|binding| binding.source == "react" && binding.name == "memo")
        && argument_count == 1
}

fn can_render_again(context: &Context, component: Node) -> bool {
    !component.list("params").is_empty() || HOOK_CALL.is_match(context.file.slice(component.start(), component.end()))
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let facts = std::cell::OnceCell::new();
    let mut found = Vec::new();
    for opening in view.nodes().filter(|node| node.is("JSXOpeningElement")) {
        let Some(name) = opening.node("name").filter(|name| name.is("JSXIdentifier")) else {
            continue;
        };
        if opening.parent().is_some_and(has_rendered_children) {
            continue;
        }
        let chain = render_functions_of(opening);
        let renders_again = chain
            .last()
            .is_some_and(|component| can_render_again(context, *component));
        let render_functions = if renders_again { chain } else { Vec::new() };
        let unstable = unstable_props(scopes, opening, &render_functions);
        if unstable.is_empty() {
            continue;
        }
        let own = facts.get_or_init(|| Arc::new(facts_of(context.file.path, context.file.program)));
        if !is_memo_component(scopes, own, name) {
            continue;
        }
        let component = name.name().unwrap_or_default();
        let advice = if render_functions.len() > 1 {
            LIST_ADVICE
        } else {
            BODY_ADVICE
        };
        let props: Vec<String> = unstable
            .iter()
            .map(|(prop, kind)| format!("`{prop}` ({})", stable_form(*kind)))
            .collect();
        let text = format!(
            "`{component}` is wrapped in `memo`, but it is given a new value for {} on each render that makes it \
             (a fallback is made whenever the value is missing), so the comparison then fails and `memo` only adds cost. {advice} When the component should render every \
             time its parent does, remove `memo` from it.",
            props.join(", ")
        );
        found.push((opening.start(), opening.end(), text));
    }
    for (start, end, text) in found {
        context.report_when(
            RULE,
            start,
            Some(end),
            text,
            vec![(WITHOUT_COMPILER.to_string(), String::new())],
        );
    }
}
