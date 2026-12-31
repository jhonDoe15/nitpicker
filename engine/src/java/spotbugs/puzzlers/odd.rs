//! IM_BAD_CHECK_FOR_ODD: `x % 2 == 1` or `!= 1` on an `int`, the constants written second, which a negative odd `x`
//! fails; priority 2, on the line in effect at the comparison. Not reported when SpotBugs knows `x` is not negative
//! (`signs::known`) or when it is a constant. Hardened, not when the code shows it is not (`signs::never_negative`).
use super::super::dumb::found::Found;
use super::super::dumb::numbers::values::{primitive, whole};
use super::super::hardened;
use super::{Method, operation, signs, uncast, written};
use tree_sitter::Node;

pub const PATTERN: &str = "IM_BAD_CHECK_FOR_ODD";

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Found<'a>> {
    let context = method.context;
    let (rest, one) = operation(context, node, "==").or_else(|| operation(context, node, "!="))?;
    let rest = uncast(context, rest);
    let (value, two) = operation(context, rest, "%")?;
    let checks = written(context, two) == Some(2)
        && written(context, one) == Some(1)
        && primitive(context, rest) == Some("int")
        && matches!(primitive(context, one), Some("int" | "char" | "short" | "byte"));
    if !checks
        || whole(context, value).is_some()
        || signs::known(method, value, 0)
        || method.narrowed.contains(&rest.id())
        || (hardened() && signs::never_negative(method, value))
    {
        return None;
    }
    let message = format!(
        "Check for oddness that won't work for negative numbers in {}",
        method.label
    );
    Some(method.found(PATTERN, node, 2, message))
}
