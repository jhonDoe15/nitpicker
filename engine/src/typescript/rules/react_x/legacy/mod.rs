//! The `eslint-plugin-react-x` rules on React APIs that newer React replaces or that belong at module level:
//! `no-class-component`, `no-context-provider`, `no-create-ref`, `no-forward-ref`,
//! `no-nested-lazy-component-declarations`, and the component rules of `nested` and `unstable`.
mod nested;
mod object_type;
mod unstable;

use super::attributes::element_full_type;
use super::render::components::{components, function_id, hint, hooks, is_class_component};
use super::render::{find_parent, is_function};
use super::{is_api, unwrap};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::view::Node;

pub const CLASS_COMPONENT: &str = "react-x/no-class-component";
pub const CONTEXT_PROVIDER: &str = "react-x/no-context-provider";
pub const CREATE_REF: &str = "react-x/no-create-ref";
pub const FORWARD_REF: &str = "react-x/no-forward-ref";
pub const NESTED_LAZY: &str = "react-x/no-nested-lazy-component-declarations";
pub const NESTED_COMPONENTS: &str = nested::RULE;
pub const UNSTABLE_CONTEXT: &str = unstable::CONTEXT_VALUE;
pub const UNSTABLE_DEFAULTS: &str = unstable::DEFAULT_PROPS;

pub const CHECKS: [(&str, fn(&mut Context)); 8] = [
    (CLASS_COMPONENT, class_component),
    (CONTEXT_PROVIDER, context_provider),
    (CREATE_REF, create_ref),
    (FORWARD_REF, forward_ref),
    (NESTED_LAZY, nested_lazy),
    (NESTED_COMPONENTS, nested::check),
    (UNSTABLE_CONTEXT, unstable::context_value),
    (UNSTABLE_DEFAULTS, unstable::default_props),
];

fn report(context: &mut Context, rule: &str, node: Node, message: &str) {
    context.report_range(rule, node.start(), Some(node.end()), message.to_string());
}

/// `isAPICall(api)`.
pub fn is_api_call(context: &Context, node: Node, api: &str) -> bool {
    node.is("CallExpression")
        && node
            .node("callee")
            .is_some_and(|callee| is_api(context, unwrap(callee), api))
}

fn all<'v>(context: &Context<'_, 'v>, kind: &[&str]) -> Vec<Node<'v>> {
    context
        .estree
        .map(|(view, _)| view.nodes().filter(|node| kind.contains(&node.kind())).collect())
        .unwrap_or_default()
}

/// `getClassComponentCollector(context).api.getAllComponents()`.
pub fn class_components<'v>(context: &Context<'_, 'v>) -> Vec<Node<'v>> {
    all(context, &["ClassDeclaration", "ClassExpression"])
        .into_iter()
        .filter(|class| is_class_component(*class))
        .collect()
}

/// `getClassId`.
pub fn class_id(class: Node) -> Option<Node> {
    class.node("id").or_else(|| {
        class
            .parent()
            .filter(|parent| parent.is("VariableDeclarator"))
            .and_then(|parent| parent.node("id"))
    })
}

/// `createLifecycleChecker(name, isStatic)`.
fn is_lifecycle(member: Node, name: &str, is_static: bool) -> bool {
    let kind = member.is("PropertyDefinition") || member.is("MethodDefinition");
    kind && member.flag("static") == is_static
        && member
            .node("key")
            .is_some_and(|key| key.is("Identifier") && key.name().as_deref() == Some(name))
}

/// Where the `class` keyword starts: the first `class` after the decorators.
fn class_keyword(context: &Context, class: Node) -> u32 {
    let from = class
        .nodes("decorators")
        .last()
        .map_or(class.start(), |decorator| decorator.end());
    let text = context.file.slice(from, class.end());
    let at = text.match_indices("class").map(|(at, _)| at).find(|at| {
        let before = text[..*at].chars().next_back();
        let after = text[at + 5..].chars().next();
        let word = |unit: Option<char>| unit.is_some_and(|unit| unit.is_alphanumeric() || unit == '_' || unit == '$');
        !word(before) && !word(after)
    });
    from + at.unwrap_or(0) as u32
}

pub fn class_component(context: &mut Context) {
    if !context.file.text.contains("Component") {
        return;
    }
    for class in class_components(context) {
        let members = class.node("body").map(|body| body.nodes("body")).unwrap_or_default();
        if members.iter().any(|member| {
            is_lifecycle(*member, "componentDidCatch", false) || is_lifecycle(*member, "getDerivedStateFromError", true)
        }) {
            continue;
        }
        let (start, end) = match class_id(class) {
            Some(id) => (id.start(), id.end()),
            None => {
                let at = class_keyword(context, class);
                (at, at + 5)
            }
        };
        context.report_range(
            CLASS_COMPONENT,
            start,
            Some(end),
            "Avoid using class components. Use function components instead.".to_string(),
        );
    }
}

pub fn context_provider(context: &mut Context) {
    if !context.file.text.contains("Provider") {
        return;
    }
    for element in all(context, &["JSXElement"]) {
        let full = element_full_type(element).unwrap_or_default();
        let mut parts: Vec<&str> = full.split('.').collect();
        let own = parts.pop();
        let context_name = parts.pop();
        if own != Some("Provider") || !context_name.is_some_and(|name| name.ends_with("Context")) {
            continue;
        }
        report(
            context,
            CONTEXT_PROVIDER,
            element,
            "In React 19, you can render '<Context>' as a provider instead of '<Context.Provider>'.",
        );
    }
}

/// Whether a function among these is an ancestor of the node.
fn inside_any(node: Node, functions: &[Node]) -> bool {
    find_parent(node, |ancestor| functions.contains(&ancestor)).is_some()
}

pub fn create_ref(context: &mut Context) {
    if !context.file.text.contains("createRef") {
        return;
    }
    let mut functions = components(context, hint::DEFAULT);
    functions.extend(hooks(context));
    for call in all(context, &["CallExpression"]) {
        if is_api_call(context, call, "createRef") && inside_any(call, &functions) {
            report(context, CREATE_REF, call, "[Deprecated] Use 'useRef' instead.");
        }
    }
}

pub fn forward_ref(context: &mut Context) {
    if !context.file.text.contains("forwardRef") {
        return;
    }
    for call in all(context, &["CallExpression"]) {
        if is_api_call(context, call, "forwardRef") {
            let node = function_id(call).unwrap_or(call);
            report(
                context,
                FORWARD_REF,
                node,
                "In React 19, 'forwardRef' is no longer necessary. Pass 'ref' as a prop instead.",
            );
        }
    }
}

pub fn nested_lazy(context: &mut Context) {
    let mut lazy: Vec<Node> = Vec::new();
    for import in all(context, &["ImportExpression"]) {
        if let Some(call) = find_parent(import, |ancestor| is_api_call(context, ancestor, "lazy"))
            && !lazy.contains(&call)
        {
            lazy.push(call);
        }
    }
    if lazy.is_empty() {
        return;
    }
    let mut significant = components(context, hint::DEFAULT);
    significant.extend(hooks(context));
    significant.extend(class_components(context));
    let message = "Do not declare lazy components inside other components or hooks. Instead, always declare them at the top level of your module.";
    for call in lazy {
        if inside_any(call, &significant) {
            report(context, NESTED_LAZY, call, message);
        }
    }
}

/// `Traverse.findParent(node, Check.isFunction)`.
pub fn enclosing_function(node: Node) -> Option<Node> {
    find_parent(node, is_function)
}
