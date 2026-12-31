//! SpotBugs' IncompatMask, measured on test code: a comparison whose one side is `x & C` or `x | C` and whose other
//! side is a constant D.
//! - BIT_AND, priority 1: `x & C` compared with `==` or `!=` with a D that has a bit C has not. BIT_AND_ZZ, priority
//!   1: C is 0 and D is 0 too. BIT_IOR, priority 1: `x | C` compared with a D that lacks a bit of C.
//! - BIT_SIGNED_CHECK: `(x & C) > 0`, `>=`, `<` or `<=`, the 0 on the right. Priority 2, or 3, which `-medium` hides,
//!   when C is within 12 bits. BIT_SIGNED_CHECK_HIGH_BIT when C is a negative `int` with at most 16 bits set, a
//!   positive one with more than 16, or the smallest or largest `long`: priority 1 for `>` and `<=`, else 2.
//!
//! C and D are the numbers javac writes or that every way to the place gives a local; a field counts only when javac
//! copies its value.
use super::super::dumb::numbers::values::{operator, primitive, whole};
use super::super::dumb::ranges::known::Known;
use super::super::fields::field_key;
use super::super::{Context, place};
use super::{Method, Single, side};
use crate::engine::source::walk;
use crate::java::types::expr::unwrap;
use tree_sitter::Node;

pub const AND: &str = "BIT_AND";
pub const ZERO: &str = "BIT_AND_ZZ";
pub const OR: &str = "BIT_IOR";
pub const SIGN: &str = "BIT_SIGNED_CHECK";
pub const HIGH: &str = "BIT_SIGNED_CHECK_HIGH_BIT";
pub const PATTERNS: &[&str] = &[AND, ZERO, OR, SIGN, HIGH];

const SMALL: std::ops::RangeInclusive<i64> = -0x1000..=0xfff;
const HALF: u32 = 16;

fn reads_field(context: &Context, node: Node) -> bool {
    let mut found = false;
    walk(node, |part| {
        found |= matches!(part.kind(), "identifier" | "field_access")
            && field_key(context, part).is_some()
            && whole(context, part).is_none();
    });
    found
}

fn constant<'a>(context: &Context<'a>, known: &Known<'_, 'a>, node: Node<'a>) -> Option<i64> {
    whole(context, node).or_else(|| {
        (!reads_field(context, node))
            .then(|| known.number(node).map(i64::from))
            .flatten()
    })
}

/// An expression past parentheses and casts javac writes nothing for.
fn plain<'a>(context: &Context, node: Node<'a>) -> Node<'a> {
    let mut node = unwrap(node);
    while node.kind() == "cast_expression" {
        let Some(value) = side(node, "value") else { break };
        if primitive(context, node) != primitive(context, value) {
            break;
        }
        node = value;
    }
    node
}

struct Masked {
    or: bool,
    mask: i64,
    long: bool,
}

fn masked<'a>(context: &Context<'a>, known: &Known<'_, 'a>, node: Node<'a>) -> Option<Masked> {
    let node = plain(context, node);
    let or = match (node.kind(), operator(context, node)) {
        ("binary_expression", "&") | ("assignment_expression", "&=") => false,
        ("binary_expression", "|") | ("assignment_expression", "|=") => true,
        _ => return None,
    };
    let (left, right) = (side(node, "left")?, side(node, "right")?);
    let mask = constant(context, known, right).or_else(|| constant(context, known, left))?;
    Some(Masked {
        or,
        mask,
        long: primitive(context, node) == Some("long"),
    })
}

fn text(value: i64, long: bool) -> String {
    if long {
        format!("0x{value:x}")
    } else {
        format!("0x{:x}", value as i32)
    }
}

fn high(mask: i64, long: bool) -> bool {
    if long {
        return mask == i64::MIN || mask == i64::MAX;
    }
    let bits = (mask as i32).count_ones();
    if mask < 0 { bits <= HALF } else { bits > HALF }
}

pub fn check<'a>(method: &Method<'_, 'a>, node: Node<'a>) -> Option<Single<'a>> {
    let (context, label) = (method.context, method.label);
    if node.kind() != "binary_expression" {
        return None;
    }
    let compared = operator(context, node);
    if !matches!(compared, "==" | "!=" | "<" | "<=" | ">" | ">=") || context.resolver.constant_boolean(node).is_some() {
        return None;
    }
    let (left, right) = (side(node, "left")?, side(node, "right")?);
    let sign = !matches!(compared, "==" | "!=");
    let (found, other) = match masked(context, method.known, left) {
        Some(found) => (found, right),
        None if !sign => (masked(context, method.known, right)?, left),
        None => return None,
    };
    let given = constant(context, method.known, other)?;
    let single = |pattern, priority, message, arguments| {
        Some(Single {
            pattern,
            line: method.after(node),
            node,
            priority,
            message,
            place: place::function(label),
            arguments,
        })
    };
    let mask = text(found.mask, found.long);
    if sign {
        if given != 0 || found.mask == 0 {
            return None;
        }
        if high(found.mask, found.long) {
            let shown = format!("{mask} ({})", found.mask);
            let priority = if matches!(compared, ">" | "<=") { 1 } else { 2 };
            let message = format!("Check for sign of bitwise operation involving {shown} in {label}");
            return single(HIGH, priority, message, vec![shown, label.to_string()]);
        }
        let priority = if SMALL.contains(&found.mask) { 3 } else { 2 };
        let message = format!("Check for sign of bitwise operation in {label}");
        return single(SIGN, priority, message, vec![label.to_string()]);
    }
    let shown = text(given, found.long);
    let arguments = vec![mask.clone(), shown.clone(), label.to_string()];
    if found.or {
        let message = format!("Incompatible bit masks in (e | {mask} == {shown}) yields constant result in {label}");
        return (found.mask & !given != 0).then(|| single(OR, 1, message, arguments)).flatten();
    }
    if found.mask == 0 && given == 0 {
        let message = format!("Check to see if ((...) & 0) == 0 in {label}");
        return single(ZERO, 1, message, vec![label.to_string()]);
    }
    let message = format!("Incompatible bit masks in (e & {mask} == {shown}) yields a constant result in {label}");
    (given & !found.mask != 0)
        .then(|| single(AND, 1, message, arguments))
        .flatten()
}
