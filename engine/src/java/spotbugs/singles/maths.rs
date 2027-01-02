//! UM_UNNECESSARY_MATH (UnnecessaryMath), measured on test code: a call of `java.lang.Math` whose result is plain from
//! the constant it gets as a `double`: any constant for `abs`, `ceil`, `floor`, `rint` and `round`, only 0 or only 0
//! and 1 for the others, and `pow(x, 0)`, `pow(x, 1)` and `atan2(x, 0)` for an `x` that is no constant. Priority 3,
//! once per line.
use super::super::Context;
use super::super::dumb::numbers::values::{fixed_local, folded, local};
use super::super::place;
use super::{Method, Single};
use crate::java::helpers::arguments;
use crate::java::types::constant::Constant;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "UM_UNNECESSARY_MATH";
const ANY: &[&str] = &["abs", "ceil", "floor", "rint", "round"];
const ZERO: &[&str] = &[
    "acos",
    "asin",
    "atan",
    "cbrt",
    "cos",
    "cosh",
    "exp",
    "expm1",
    "log",
    "log10",
    "sin",
    "sinh",
    "sqrt",
    "tan",
    "tanh",
    "toDegrees",
    "toRadians",
];
const ONE: &[&str] = &["acos", "asin", "atan", "cbrt", "exp", "log", "log10", "sqrt", "toDegrees"];

/// The number javac writes for an argument; of `c ? x : y` SpotBugs sees the last one.
fn number(context: &Context, node: Node) -> Option<f64> {
    let node = unwrap(node);
    if node.kind() == "ternary_expression" {
        return number(context, node.child_by_field_name("alternative")?);
    }
    if local(context, node) && fixed_local(context, node).is_none() {
        return None;
    }
    match folded(context, node)? {
        Constant::Int(value) => Some(f64::from(value)),
        Constant::Long(value) => Some(value as f64),
        Constant::Char(value) => Some(f64::from(value)),
        Constant::Float(value) => Some(f64::from(value)),
        Constant::Double(value) => Some(value),
        _ => None,
    }
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let context = method.context;
    let name = (node.kind() == "method_invocation")
        .then(|| node.child_by_field_name("name"))
        .flatten()
        .map(|name| context.text(name))?;
    let two = matches!(name, "pow" | "atan2");
    if !two && !ANY.contains(&name) && !ZERO.contains(&name) {
        return None;
    }
    let given = arguments(node);
    let value = number(context, *given.last()?)?;
    let call = context.resolver.resolve_call(node)?;
    if call.declaring != "java.lang.Math" || !matches!(call.method.parameters.first(), Some(Type::Primitive("double"))) {
        return None;
    }
    let plain = match given[..] {
        [_] => ANY.contains(&name) || value == 0.0 && ZERO.contains(&name) || value == 1.0 && ONE.contains(&name),
        [other, _] => (value == 0.0 || value == 1.0 && name == "pow") && number(context, other).is_none(),
        _ => false,
    };
    plain.then(|| Single {
        pattern: PATTERN,
        line: method.called(node),
        node,
        priority: 3,
        message: "Method calls static Math class method on a constant value".to_string(),
        place: place::function(method.label),
        arguments: Vec::new(),
    })
}
