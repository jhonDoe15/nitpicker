//! Rules of `eslint-plugin-react-x` and `eslint-plugin-react-dom` on the shared parse, reported under their plugin
//! names; the preset adds its hints when it replays them.
mod attributes;
mod dom;
mod index_key;
mod missing_key;

use super::Context;
use super::support::view::Node;

pub const RULES: &[&str] = &[dom::INNER_HTML, dom::BUTTON_TYPE, dom::TARGET_BLANK, index_key::RULE, missing_key::RULE];

pub(crate) const TYPE_EXPRESSIONS: [&str; 5] = ["TSAsExpression", "TSTypeAssertion", "TSNonNullExpression", "TSSatisfiesExpression", "TSInstantiationExpression"];

pub fn check(context: &mut Context) {
    dom::check(context);
    index_key::check(context);
    missing_key::check(context);
}

/// `Extract.unwrap`: under type expressions and optional chains.
pub fn unwrap(node: Node) -> Node {
    let mut current = node;
    while TYPE_EXPRESSIONS.contains(&current.kind()) || current.is("ChainExpression") {
        match current.node("expression") {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

/// `Extract.getCalleeName`.
pub fn callee_name(call: Node) -> Option<String> {
    let callee = unwrap(call.node("callee")?);
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    let property = callee.node("property").filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"))?;
    property.name().map(|name| name.into_owned())
}

/// `Extract.getFullyQualifiedName`.
fn qualified_name(context: &Context, node: Node) -> String {
    let expression = unwrap(node);
    let text = || context.file.slice(expression.start(), expression.end()).to_string();
    match expression.kind() {
        "Identifier" | "JSXIdentifier" | "PrivateIdentifier" => expression.name().map(|name| name.into_owned()).unwrap_or_default(),
        "MemberExpression" if expression.flag("computed") => text(),
        "MemberExpression" | "JSXMemberExpression" => {
            let part = |key: &str| expression.node(key).map(|part| qualified_name(context, part)).unwrap_or_default();
            format!("{}.{}", part("object"), part("property"))
        }
        "JSXNamespacedName" => {
            let part = |key: &str| expression.node(key).and_then(|part| part.name()).unwrap_or_default();
            format!("{}:{}", part("namespace"), part("name"))
        }
        "JSXText" => expression.text("value").map(|value| value.into_owned()).unwrap_or_default(),
        "Literal" => expression.text("raw").map(|raw| raw.into_owned()).unwrap_or_else(text),
        _ => text(),
    }
}

/// `isAPI(api)`: the node names the React API by its last segments.
pub fn is_api(context: &Context, node: Node, api: &str) -> bool {
    let name = qualified_name(context, node);
    name == api || name.ends_with(&format!(".{api}"))
}
