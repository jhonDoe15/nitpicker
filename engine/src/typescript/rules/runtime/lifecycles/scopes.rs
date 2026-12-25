//! Ported from `shared/scopes.mts`: the function, class and method around a node, loops, calls and React components.
use crate::typescript::rules::runtime::walk::name_of;
use crate::typescript::rules::support::nodes::fills;
pub use crate::typescript::rules::support::nodes::is_function;
use crate::typescript::rules::support::view::Node;

const LOOPS: &[&str] = &[
    "ForStatement",
    "ForInStatement",
    "ForOfStatement",
    "WhileStatement",
    "DoWhileStatement",
];
const ITERATORS: &[&str] = &["forEach", "map", "flatMap", "filter", "reduce", "some", "every"];

/// `depthFirst(root, childrenOf)`: the children of a program are its statements.
pub fn all_nodes(root: Node) -> Vec<Node> {
    if root.is("Program") {
        let mut found = vec![root];
        for statement in root.nodes("body") {
            found.extend(statement.descendants());
        }
        found
    } else {
        root.descendants()
    }
}

pub fn nearest_function(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| is_function(*ancestor))
}

pub fn nearest_class(node: Node) -> Option<Node> {
    node.ancestors().find(|ancestor| ancestor.is("ClassBody"))
}

fn is_method_function(function: Node) -> bool {
    let method = function.parent().is_some_and(|parent| parent.is("MethodDefinition"));
    method || fills(function, "PropertyDefinition", "value")
}

pub fn is_constructor_function(function: Node) -> bool {
    function
        .parent()
        .is_some_and(|parent| parent.is("MethodDefinition") && parent.text("kind").as_deref() == Some("constructor"))
}

/// The outermost function around a node that is a method or a class field's function.
pub fn enclosing_method(node: Node) -> Option<Node> {
    node.ancestors()
        .filter(|ancestor| is_function(*ancestor))
        .filter(|function| is_method_function(*function))
        .last()
}

pub fn inside_loop(node: Node, boundary: Node) -> bool {
    for ancestor in node.ancestors() {
        if ancestor == boundary {
            return false;
        }
        if LOOPS.contains(&ancestor.kind()) {
            return true;
        }
        if is_function(ancestor) {
            let iterated = ancestor
                .parent()
                .filter(|parent| parent.is("CallExpression"))
                .and_then(|parent| parent.node("callee"));
            let method = iterated
                .filter(|callee| callee.is("MemberExpression"))
                .and_then(|callee| name_of(callee.node("property")));
            if method.is_some_and(|name| ITERATORS.contains(&name.as_str())) {
                return true;
            }
        }
    }
    false
}

pub fn calls_in(root: Node) -> Vec<Node> {
    all_nodes(root)
        .into_iter()
        .filter(|node| node.is("CallExpression"))
        .collect()
}

pub fn callee_property(call: Node) -> Option<String> {
    let callee = call.node("callee")?;
    if callee.is("MemberExpression") && !callee.flag("computed") {
        return name_of(callee.node("property"));
    }
    if callee.is("Identifier") {
        name_of(Some(callee))
    } else {
        None
    }
}

pub fn is_hook_name(name: Option<&str>) -> bool {
    name.is_some_and(|name| {
        name.strip_prefix("use")
            .and_then(|rest| rest.chars().next())
            .is_some_and(|c| c.is_ascii_uppercase())
    })
}

fn is_component_or_hook(function: Node) -> bool {
    let name = super::close::function_name(function);
    if name.is_none() || is_method_function(function) {
        return false;
    }
    if is_hook_name(name.as_deref()) {
        return true;
    }
    name.is_some_and(|name| name.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
        && function.node("body").is_some_and(|body| {
            body.descendants().into_iter().any(|node| {
                matches!(node.kind(), "JSXElement" | "JSXFragment")
                    || (node.is("CallExpression") && is_hook_name(callee_property(node).as_deref()))
            })
        })
}

/// The name of the hook a function is the first argument of.
pub fn hook_callback_of(function: Node) -> Option<String> {
    let parent = function
        .parent()
        .filter(|parent| parent.is("CallExpression") && parent.nodes("arguments").first() == Some(&function))?;
    callee_property(parent)
}

pub fn react_component(node: Node) -> Option<Node> {
    node.ancestors()
        .filter(|ancestor| is_function(*ancestor))
        .find(|function| is_component_or_hook(*function))
}

/// `sourceCode.getText(node)`.
pub fn source_of<'t>(source: &'t str, node: Node) -> &'t str {
    &source[node.start() as usize..node.end() as usize]
}
