//! `standInShape` of `no-placeholder-implementation`: the kind of stand-in a statement is by its shape alone.
use crate::typescript::rules::support::view::Node;

const TYPE_WRAPPERS: [&str; 5] = ["TSAsExpression", "TSSatisfiesExpression", "TSNonNullExpression", "TSTypeAssertion", "ChainExpression"];
const DELAY_NAMES: [&str; 4] = ["sleep", "delay", "wait", "setTimeout"];
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shape {
    Literal,
    Data,
    Delay,
    Copy,
    Empty,
}

impl Shape {
    pub fn text(self) -> &'static str {
        match self {
            Shape::Literal => "it returns a fixed value",
            Shape::Data => "it is a fixed list of data",
            Shape::Delay => "it only waits",
            Shape::Copy => "it passes a value on unchanged",
            Shape::Empty => "the function does nothing",
        }
    }
}

pub fn is_function(node: Node) -> bool {
    FUNCTIONS.contains(&node.kind())
}

fn plain(node: Node) -> Node {
    let mut current = node;
    while TYPE_WRAPPERS.contains(&current.kind()) {
        match current.node("expression") {
            Some(inner) => current = inner,
            None => break,
        }
    }
    current
}

fn fixed_properties<'v>(node: Node<'v>) -> Option<Vec<Node<'v>>> {
    let properties = node.list("properties");
    let values: Vec<Node> = properties.iter().flatten().filter(|property| property.is("Property") && !property.flag("computed")).filter_map(|property| property.node("value")).collect();
    (values.len() == properties.len()).then_some(values)
}

fn fixed_elements<'v>(node: Node<'v>) -> Option<Vec<Node<'v>>> {
    let elements = node.list("elements");
    let values: Vec<Node> = elements.iter().flatten().filter(|element| !element.is("SpreadElement")).copied().collect();
    (values.len() == elements.len()).then_some(values)
}

fn is_fixed_leaf(node: Node) -> bool {
    if node.is("UnaryExpression") {
        return node.text("operator").as_deref() == Some("-") && node.node("argument").is_some_and(|argument| argument.is("Literal"));
    }
    if node.is("TemplateLiteral") {
        return node.list("expressions").is_empty();
    }
    node.is("Literal")
}

fn fixed_parts<'v>(node: Node<'v>) -> Option<Vec<Node<'v>>> {
    if node.is("ArrayExpression") {
        return fixed_elements(node);
    }
    if node.is("ObjectExpression") {
        return fixed_properties(node);
    }
    is_fixed_leaf(node).then(Vec::new)
}

fn is_fixed_value(value: Node) -> bool {
    let mut pending = vec![value];
    while let Some(item) = pending.pop() {
        match fixed_parts(plain(item)) {
            Some(parts) => pending.extend(parts),
            None => return false,
        }
    }
    true
}

fn is_collection(value: Node) -> bool {
    let node = plain(value);
    (node.is("ArrayExpression") && !node.list("elements").is_empty()) || (node.is("ObjectExpression") && !node.list("properties").is_empty())
}

fn is_reference(value: Node) -> bool {
    let node = plain(value);
    node.is("Identifier") && node.name().as_deref() != Some("undefined")
}

fn is_function_level(statement: Node) -> bool {
    statement.parent().is_some_and(|block| block.is("BlockStatement") && block.parent().is_some_and(is_function))
}

fn is_timer_call(node: Node) -> bool {
    node.is("CallExpression")
        && node.node("callee").is_some_and(|callee| callee.is("Identifier") && callee.name().is_some_and(|name| DELAY_NAMES.contains(&name.as_ref())))
}

fn timer_promise(node: Node) -> bool {
    node.is("NewExpression")
        && node.node("callee").is_some_and(|callee| callee.is("Identifier") && callee.name().as_deref() == Some("Promise"))
        && node.list("arguments").first().copied().flatten().is_some_and(|executor| {
            executor.is("ArrowFunctionExpression") && executor.node("body").is_some_and(is_timer_call)
        })
}

fn is_delay(expression: Node) -> bool {
    expression.is("AwaitExpression") && expression.node("argument").is_some_and(|argument| timer_promise(argument) || is_timer_call(argument))
}

fn declared_shape(statement: Node) -> Option<Shape> {
    let declarations = statement.list("declarations");
    let init = match declarations.as_slice() {
        [Some(declarator)] => declarator.node("init")?,
        _ => return None,
    };
    if is_collection(init) && is_fixed_value(init) {
        return Some(Shape::Data);
    }
    is_reference(init).then_some(Shape::Copy)
}

fn expression_shape(expression: Node) -> Option<Shape> {
    if is_delay(expression) {
        return Some(Shape::Delay);
    }
    let copies = expression.is("AssignmentExpression")
        && expression.text("operator").as_deref() == Some("=")
        && expression.node("right").is_some_and(is_reference);
    copies.then_some(Shape::Copy)
}

pub fn stand_in_shape(statement: Node) -> Option<Shape> {
    if statement.is("ReturnStatement") {
        let argument = statement.node("argument")?;
        return (is_function_level(statement) && is_fixed_value(argument)).then_some(Shape::Literal);
    }
    if statement.is("VariableDeclaration") {
        return declared_shape(statement);
    }
    if statement.is("ExpressionStatement") {
        return statement.node("expression").and_then(expression_shape);
    }
    None
}
