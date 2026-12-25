//! `react-components.mts`: the component functions of a file with the `if` statements they hold.
use crate::typescript::rules::react::{is_function, name_of};
use crate::typescript::rules::support::view::Node;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;

static COMPONENT_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z][A-Za-z0-9]*$").expect("pattern"));

/// A function that returns JSX and holds `if` statements, in source order.
pub struct Component<'s> {
    pub function: Node<'s>,
    pub ifs: Vec<Node<'s>>,
}

#[derive(Default)]
struct Frame<'s> {
    returns_jsx: bool,
    ifs: Vec<Node<'s>>,
}

/// `isJsxValue`: an element or fragment, also as the branch of a conditional or an operand of a logical expression.
fn is_jsx_value(expression: Option<Node>) -> bool {
    let mut pending = vec![expression];
    let mut at = 0;
    while at < pending.len() {
        let Some(node) = pending[at] else {
            at += 1;
            continue;
        };
        at += 1;
        match node.kind() {
            "JSXElement" | "JSXFragment" => return true,
            "ConditionalExpression" => pending.extend([node.node("consequent"), node.node("alternate")]),
            "LogicalExpression" => pending.extend([node.node("left"), node.node("right")]),
            _ => {}
        }
    }
    false
}

fn call_name(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return name_of(Some(callee));
    }
    if callee.is("MemberExpression") {
        name_of(callee.node("property"))
    } else {
        None
    }
}

/// `declaratorOf`: the variable declarator a function is bound to, directly or as the argument of a `memo` or
/// `forwardRef` call.
fn declarator_name(function: Node) -> Option<String> {
    let parent = function.parent()?;
    let wrapper = parent.is("CallExpression")
        && parent
            .node("callee")
            .and_then(call_name)
            .is_some_and(|name| name == "memo" || name == "forwardRef");
    let holder = if wrapper { parent.parent()? } else { parent };
    let id = holder
        .node("id")
        .filter(|id| holder.is("VariableDeclarator") && id.is("Identifier"))?;
    name_of(Some(id))
}

fn function_name(function: Node) -> Option<String> {
    name_of(function.node("id")).or_else(|| declarator_name(function))
}

/// `componentVisitor`: every component function with the `if` statements nearest to it.
pub fn components<'s>(nodes: impl Iterator<Item = Node<'s>>) -> Vec<Component<'s>> {
    let mut frames: HashMap<u32, Frame<'s>> = HashMap::new();
    let mut order: Vec<Node<'s>> = Vec::new();
    for node in nodes {
        match node.kind() {
            "FunctionDeclaration" | "FunctionExpression" | "ArrowFunctionExpression" => {
                let body = node.node("body").filter(|body| !body.is("BlockStatement"));
                frames.insert(
                    node.index,
                    Frame {
                        returns_jsx: is_jsx_value(body),
                        ifs: Vec::new(),
                    },
                );
                order.push(node);
            }
            "ReturnStatement" | "IfStatement" => {
                let Some(frame) = node
                    .ancestors()
                    .find(|ancestor| is_function(*ancestor))
                    .and_then(|f| frames.get_mut(&f.index))
                else {
                    continue;
                };
                if node.is("IfStatement") {
                    frame.ifs.push(node);
                } else if is_jsx_value(node.node("argument")) {
                    frame.returns_jsx = true;
                }
            }
            _ => {}
        }
    }
    let mut found = Vec::new();
    for function in order {
        let frame = frames.remove(&function.index).unwrap_or_default();
        let named = function_name(function).is_some_and(|name| COMPONENT_NAME.is_match(&name));
        if frame.returns_jsx && named {
            found.push(Component {
                function,
                ifs: frame.ifs,
            });
        }
    }
    found
}
