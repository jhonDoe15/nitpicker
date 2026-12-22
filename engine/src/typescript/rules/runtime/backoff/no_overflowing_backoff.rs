//! `no-overflowing-backoff`: an exponential delay that wraps around or grows without limit for a large attempt
//! count. Ported from `no-overflowing-backoff.mts`.
use super::text_forms::{bounds_exponent, min_with_word};
use crate::typescript::rules::support::view::{Node, Value};
use crate::typescript::rules::Context;
use crate::typescript::rules::support::nodes::{ASSERTION_FORMS, unwrap};

const RULE: &str = "no-overflowing-backoff";
const FUNCTIONS: [&str; 3] = ["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"];

struct Growth<'v> {
    exponent: Node<'v>,
    shift: bool,
}

/// `/attempt|retr(?:y|ies)|tries|backoff|failure/iu`
fn is_retry_name(name: &str) -> bool {
    let folded: String = name.chars().flat_map(char::to_lowercase).map(|character| if character == '\u{17f}' { 's' } else { character }).collect();
    ["attempt", "retry", "retries", "tries", "backoff", "failure"].iter().any(|word| folded.contains(word))
}

/// `/^(?:setTimeout|sleep|delay|wait|waitFor|timeout)$/iu`
fn is_timer_call(name: &str) -> bool {
    let folded: String = name.chars().flat_map(char::to_lowercase).map(|character| if character == '\u{17f}' { 's' } else { character }).collect();
    matches!(folded.as_str(), "settimeout" | "sleep" | "delay" | "wait" | "waitfor" | "timeout")
}

fn is_number(node: Node, value: f64) -> bool {
    node.is("Literal") && node.get("value") == Value::Number(value)
}

fn unwrapped(node: Node) -> Node {
    unwrap(node, ASSERTION_FORMS)
}

/// `mathMethodOf`: the method of a `Math.method(...)` call.
fn math_method_of(node: Node) -> Option<String> {
    let callee = node.node("callee").filter(|callee| node.is("CallExpression") && callee.is("MemberExpression"))?;
    callee.node("object").filter(|object| object.is("Identifier") && object.name().as_deref() == Some("Math"))?;
    let property = callee.node("property").filter(|property| property.is("Identifier"))?;
    property.name().map(|name| name.into_owned())
}

fn growth_of(node: Node<'_>) -> Option<Growth<'_>> {
    let value = unwrapped(node);
    if value.is("BinaryExpression") {
        let right = value.node("right").filter(|right| !right.is("Literal"));
        let left = value.node("left");
        if let Some(exponent) = right {
            let operator = value.text("operator");
            if operator.as_deref() == Some("**") && left.is_some_and(|left| is_number(left, 2.0)) {
                return Some(Growth { exponent, shift: false });
            }
            if operator.as_deref() == Some("<<") && left.is_some_and(|left| is_number(left, 1.0)) {
                return Some(Growth { exponent, shift: true });
            }
        }
    }
    if value.is("CallExpression") && math_method_of(value).as_deref() == Some("pow") {
        let arguments = value.list("arguments");
        if let [Some(base), Some(exponent)] = arguments.as_slice() && is_number(*base, 2.0) && !exponent.is("Literal") && !exponent.is("SpreadElement") {
            return Some(Growth { exponent: *exponent, shift: false });
        }
    }
    None
}

fn offset_base(value: Node) -> Option<Node> {
    let offset = value.is("BinaryExpression")
        && matches!(value.text("operator").as_deref(), Some("-" | "+"))
        && value.node("right").is_some_and(|right| right.is("Literal"));
    if offset { value.node("left") } else { None }
}

fn core_of(node: Node) -> Node {
    let mut core = unwrapped(node);
    while let Some(base) = offset_base(core) {
        core = unwrapped(base);
    }
    core
}

fn name_of(node: Node) -> Option<String> {
    if node.is("Identifier") {
        return node.name().map(|name| name.into_owned());
    }
    let property = node.node("property").filter(|property| node.is("MemberExpression") && property.is("Identifier"))?;
    property.name().map(|name| name.into_owned())
}

/// `enclosingUnit`: the function a node is in, or the top level statement.
fn enclosing_unit(node: Node) -> Node {
    let chain: Vec<Node> = node.ancestors().filter(|ancestor| !ancestor.is("Program")).collect();
    chain.iter().find(|ancestor| FUNCTIONS.contains(&ancestor.kind())).or(chain.last()).copied().unwrap_or(node)
}

fn text_of<'a>(source: &'a str, node: Node) -> &'a str {
    source.get(node.start() as usize..node.end() as usize).unwrap_or_default()
}

fn is_timer_argument(node: Node) -> bool {
    let mut current = node;
    while let Some(parent) = current.parent() {
        if parent.is("CallExpression") && parent.nodes("arguments").contains(&current) {
            return parent.node("callee").and_then(name_of).is_some_and(|callee| is_timer_call(&callee));
        }
        if !matches!(parent.kind(), "BinaryExpression" | "TSAsExpression" | "TemplateLiteral") {
            return false;
        }
        current = parent;
    }
    false
}

fn clamped(source: &str, product: Node) -> bool {
    for parent in product.ancestors() {
        if math_method_of(parent).as_deref() == Some("min") {
            return true;
        }
        if parent.is("VariableDeclarator") && let Some(id) = parent.node("id").filter(|id| id.is("Identifier")) {
            return min_with_word(text_of(source, enclosing_unit(parent)), &id.name().unwrap_or_default());
        }
        if !matches!(parent.kind(), "BinaryExpression" | "TSAsExpression") {
            return false;
        }
    }
    false
}

fn finding(source: &str, node: Node) -> Option<String> {
    let growth = growth_of(node.node("left")?).or_else(|| growth_of(node.node("right")?))?;
    let exponent = text_of(source, growth.exponent);
    if bounds_exponent(text_of(source, enclosing_unit(node)), text_of(source, core_of(growth.exponent))) {
        return None;
    }
    let retry = name_of(core_of(growth.exponent)).is_some_and(|name| is_retry_name(&name));
    if !(retry || is_timer_argument(node)) || (!growth.shift && clamped(source, node)) {
        return None;
    }
    let message = if growth.shift {
        "`1 << {{exponent}}` wraps around at 32 bits, so the delay turns negative or small for a large `{{exponent}}`; cap the exponent (`Math.min({{exponent}}, 10)`) before the shift, or use `2 ** {{exponent}}` and clamp the delay with `Math.min`."
    } else {
        "`2 ** {{exponent}}` grows without limit, so the delay reaches `Infinity` and `setTimeout` treats a delay above 2147483647 ms as 1 ms (retries then spin); clamp it with `Math.min(delay, maxDelay)`, or cap `{{exponent}}` first."
    };
    Some(message.replace("{{exponent}}", exponent))
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    let source = context.file.text;
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| node.is("BinaryExpression") && node.text("operator").as_deref() == Some("*")) {
        if let Some(message) = finding(source, node) {
            found.push((node.start(), node.end(), message));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
