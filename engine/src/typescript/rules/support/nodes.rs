//! Small questions about ESTree view nodes that many rules ask: names, wrappers and parenthesized types.
use super::view::{Node, Value};
use std::borrow::Cow;

mod names;
mod places;
mod shapes;
mod values;

pub use names::*;
pub use places::*;
pub use shapes::*;
pub use values::*;

pub const ASSERTIONS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSTypeAssertion",
    "TSNonNullExpression",
];
pub const ASSERTION_FORMS: &[&str] = &["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression"];
/// The wrappers that keep an expression's value: type assertions, `!` and optional chains.
pub const TYPE_WRAPPERS: &[&str] = &[
    "TSAsExpression",
    "TSSatisfiesExpression",
    "TSNonNullExpression",
    "TSTypeAssertion",
    "ChainExpression",
];
/// The wrappers that keep an expression's value apart from its nullness.
pub const NULLISH_WRAPPERS: &[&str] = &["ChainExpression", "TSNonNullExpression", "TSAsExpression"];

/// The expression inside a wrapper of one of these kinds, which holds it as `expression`.
pub fn wrapped<'v>(node: Node<'v>, kinds: &[&str]) -> Option<Node<'v>> {
    kinds.contains(&node.kind()).then(|| node.node("expression")).flatten()
}

/// The expression inside any number of wrappers of these kinds.
pub fn unwrap<'v>(mut node: Node<'v>, kinds: &[&str]) -> Node<'v> {
    while let Some(inner) = wrapped(node, kinds) {
        node = inner;
    }
    node
}

/// The outermost wrapper of these kinds around the node, or the node.
pub fn outermost<'v>(mut node: Node<'v>, kinds: &[&str]) -> Node<'v> {
    while let Some(wrapper) = node.parent().filter(|parent| wrapped(*parent, kinds) == Some(node)) {
        node = wrapper;
    }
    node
}

/// The type inside any number of parentheses.
pub fn unparenthesized_type(mut node: Node) -> Node {
    while let Some(inner) = node.node("typeAnnotation").filter(|_| node.is("TSParenthesizedType")) {
        node = inner;
    }
    node
}

/// Whether the text of the inner node lies in the text of the outer one.
pub fn holds(outer: Node, inner: Node) -> bool {
    outer.start() <= inner.start() && inner.end() <= outer.end()
}

/// Whether the node is an identifier of that name.
pub fn is_identifier(node: Option<Node>, name: &str) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().as_deref() == Some(name))
}

/// Whether the node is an identifier of one of these names.
pub fn is_identifier_in(node: Option<Node>, names: &[&str]) -> bool {
    node.is_some_and(|node| node.is("Identifier") && node.name().is_some_and(|name| names.contains(&name.as_ref())))
}

/// The name of a node that may be missing.
pub fn name_of(node: Option<Node>) -> Option<String> {
    node?.name().map(Cow::into_owned)
}

/// Whether the node is a function with a body of its own.
pub fn is_function(node: Node) -> bool {
    matches!(
        node.kind(),
        "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression"
    )
}

/// The innermost function around the node.
pub fn enclosing_function(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| is_function(*ancestor))
}

/// Whether the node is the callee of a call.
pub fn is_called(node: Node) -> bool {
    fills(node, "CallExpression", "callee")
}

/// The next call of a chain: `a().b()` around `a()`.
pub fn chained_call(call: Node) -> Option<Node> {
    let member = call
        .parent()
        .filter(|member| member.is("MemberExpression") && member.node("object") == Some(call))?;
    member
        .parent()
        .filter(|outer| outer.is("CallExpression") && outer.node("callee") == Some(member))
}

/// The text of a string literal.
pub fn literal_text(node: Option<Node>) -> Option<String> {
    let node = node.filter(|node| node.is("Literal") && matches!(node.get("value"), Value::Text(..)))?;
    node.text("value").map(Cow::into_owned)
}

/// Whether the name is `use` followed by a capital letter.
pub fn is_hook_name(name: &str) -> bool {
    name.strip_prefix("use")
        .and_then(|rest| rest.chars().next())
        .is_some_and(|next| next.is_ascii_uppercase())
}

pub fn unwrap_expression(mut node: Node) -> Node {
    const WRAPPERS: [&str; 4] = [
        "TSAsExpression",
        "TSSatisfiesExpression",
        "TSNonNullExpression",
        "ChainExpression",
    ];
    while WRAPPERS.contains(&node.kind()) {
        match node.node("expression") {
            Some(inner) => node = inner,
            None => break,
        }
    }
    node
}

pub fn literal_string(node: Node) -> Option<String> {
    if !node.is("Literal") {
        return None;
    }
    match node.get("value") {
        value @ Value::Text(..) => node.view.text(value).map(Cow::into_owned),
        _ => None,
    }
}

pub fn key_name(key: Node, computed: bool) -> Option<String> {
    if key.is("Identifier") && !computed {
        return name_of(Some(key));
    }
    if let Some(text) = literal_string(key) {
        return Some(text);
    }
    if key.is("MemberExpression") && name_of(key.node("object")).as_deref() == Some("Symbol") {
        let name = name_of(key.node("property"));
        return matches!(name.as_deref(), Some("dispose" | "asyncDispose")).then(|| "dispose".to_string());
    }
    None
}

/// Whether a `try` with a `catch` in the same function, arrow functions aside, handles a failure of the node.
pub fn is_inside_try(node: Node) -> bool {
    let scope = node
        .ancestors()
        .find(|at| at.is("FunctionDeclaration") || at.is("FunctionExpression"));
    node.ancestors().any(|ancestor| {
        ancestor.is("TryStatement")
            && ancestor.node("handler").is_some()
            && ancestor.node("block").is_some_and(|block| block.contains(node))
            && scope.is_none_or(|scope| scope.contains(ancestor))
    })
}

/// `functionBinding`: the name a function is called by in its file.
pub fn function_binding(function: Node) -> Option<Node> {
    if function.is("FunctionDeclaration") {
        return function.node("id");
    }
    let declarator = function.parent().filter(|parent| parent.is("VariableDeclarator"))?;
    declarator.node("id").filter(|id| id.is("Identifier"))
}

/// The name an import or export specifier takes from its module.
pub fn imported_name(specifier: Node) -> Option<String> {
    let imported = specifier.node("imported")?;
    if imported.is("Identifier") {
        imported.name().map(Cow::into_owned)
    } else {
        imported.text("value").map(Cow::into_owned)
    }
}
