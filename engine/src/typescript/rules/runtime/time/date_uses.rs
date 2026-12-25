//! `date-uses.mts`: how the value of a node is used as a calendar date a person sees or enters.
use crate::typescript::rules::runtime::processes::resolve::wrapped_expression;
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::view::{Node, Value};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Use {
    State,
    Input,
    Fallback,
}

const STATE_HOOKS: [&str; 4] = ["useState", "useForm", "useFormik", "useReducer"];
const INPUT_ATTRIBUTES: [&str; 4] = ["value", "defaultValue", "min", "max"];
const PASS_THROUGH: [&str; 6] = [
    "ConditionalExpression",
    "ArrayExpression",
    "ObjectExpression",
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
];

/// `calleeName` of `call-text.mts`: a called identifier, or the plain property of a member.
fn plain_callee_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return name_of(Some(callee));
    }
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    name_of(Some(property))
}

/// `calleeNameOf` of `syntax-views.mts`.
fn callee_name_of(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return name_of(Some(callee));
    }
    if callee.is("MemberExpression") && !callee.flag("computed") {
        name_of(callee.node("property"))
    } else {
        None
    }
}

/// `/(?:^d|D)ate$/u`
fn is_date_name(name: &str) -> bool {
    name == "date" || name.ends_with("Date")
}

fn is_date_named(node: Node) -> bool {
    let mut inner = node;
    while let Some(next) = wrapped_expression(inner, &["ChainExpression"]) {
        inner = next;
    }
    plain_callee_name(inner).is_some_and(|name| is_date_name(&name))
}

fn is_date_input(attribute: Node) -> bool {
    let named = attribute
        .node("name")
        .filter(|name| name.is("JSXIdentifier"))
        .and_then(|name| name.name());
    if !named.is_some_and(|name| INPUT_ATTRIBUTES.contains(&name.as_ref())) {
        return false;
    }
    let Some(element) = attribute.parent() else {
        return false;
    };
    element.nodes("attributes").into_iter().any(|other| {
        other.is("JSXAttribute")
            && other.node("name").and_then(|name| name.text("name")).as_deref() == Some("type")
            && other.node("value").is_some_and(|value| {
                value.is("Literal")
                    && value.text("value").as_deref() == Some("date")
                    && matches!(value.get("value"), Value::Text(..))
            })
    })
}

fn state_use(node: Node, parent: Node) -> Option<Use> {
    let hook = parent.is("CallExpression")
        && parent.nodes("arguments").contains(&node)
        && parent
            .node("callee")
            .and_then(callee_name_of)
            .is_some_and(|name| STATE_HOOKS.contains(&name.as_str()));
    hook.then_some(Use::State)
}

fn input_use(parent: Node) -> Option<Use> {
    let attribute = parent
        .parent()
        .filter(|attribute| parent.is("JSXExpressionContainer") && attribute.is("JSXAttribute"))?;
    is_date_input(attribute).then_some(Use::Input)
}

fn fallback_use(node: Node, parent: Node) -> Option<Use> {
    let fallback = parent.is("LogicalExpression")
        && parent.node("right") == Some(node)
        && parent.text("operator").as_deref() != Some("&&")
        && parent.node("left").is_some_and(is_date_named);
    fallback.then_some(Use::Fallback)
}

fn use_at(node: Node) -> Option<Use> {
    let parent = node.parent()?;
    state_use(node, parent)
        .or_else(|| input_use(parent))
        .or_else(|| fallback_use(node, parent))
}

fn is_lazy_initializer(node: Node, parent: Node) -> bool {
    let Some(call) = parent.parent().filter(|call| call.is("CallExpression")) else {
        return false;
    };
    parent.is("ArrowFunctionExpression")
        && parent.node("body") == Some(node)
        && parent.list("params").is_empty()
        && call.list("arguments").first().copied().flatten() == Some(parent)
        && call.node("callee").and_then(callee_name_of).as_deref() == Some("useState")
}

fn passes(node: Node, parent: Node) -> bool {
    if PASS_THROUGH.contains(&parent.kind()) {
        return true;
    }
    match parent.kind() {
        "Property" => parent.node("value") == Some(node),
        "LogicalExpression" => parent.text("operator").as_deref() != Some("&&"),
        _ => is_lazy_initializer(node, parent),
    }
}

fn carrier(node: Node) -> Option<Node> {
    let parent = node.parent()?;
    (use_at(node).is_none() && passes(node, parent)).then_some(parent)
}

/// `dateUseOf`: how the value of `node` is used as a calendar date a person sees or enters, if it is.
pub fn date_use_of(node: Node) -> Option<Use> {
    let mut reached = node;
    while let Some(next) = carrier(reached) {
        reached = next;
    }
    use_at(reached)
}
