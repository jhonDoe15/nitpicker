//! The fixes that one array step needs the item types for: `findBooleanFix` (`find-boolean-fix.mts`), `mapFlatFix`
//! (`map-flat-fix.mts`) and `lengthCheckFix` (`length-check-fix.mts`).
use super::copies::starts_from_sized_array;
use super::{is_global_name, token_after};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::{member_chain, outer_of, unwrapped};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{has_comment_in, text_of, token_char_after, token_char_before};
use crate::typescript::rules::support::view::{Node, Value};

const EQUALITY: &[&str] = &["===", "!==", "==", "!="];

fn operator_start(context: &Context, binary: Node, operator: &str) -> Option<u32> {
    let mut at = binary.node("left")?.end();
    loop {
        at = token_after(context, at)?;
        if context.file.text[at as usize..].starts_with(operator) {
            return Some(at);
        }
        at += context.file.text[at as usize..].chars().next()?.len_utf8() as u32;
    }
}

/// `comparison`: the comparison with nothing goes, and a negation comes where it tested for no match.
fn without_comparison(context: &Context, binary: Node, operator: &str, call_on_left: bool) -> Option<Vec<Edit>> {
    let negation = if operator.starts_with('=') { "!" } else { "" };
    let start = operator_start(context, binary, operator)?;
    let (from, to) = if call_on_left {
        let (last, character) = token_char_before(context, start)?;
        (last + character.len_utf8() as u32, binary.end())
    } else {
        (binary.start(), token_after(context, start + operator.len() as u32)?)
    };
    if has_comment_in(context, from, to) {
        return None;
    }
    Some(if call_on_left {
        vec![Edit::insert(binary.start(), negation), Edit::remove(from, to)]
    } else {
        vec![Edit::replace(from, to, negation)]
    })
}

fn is_nothing(context: &Context, node: Node, operator: &str) -> bool {
    if node.is("Identifier") {
        return node.name().as_deref() == Some("undefined") && is_global_name(context, node, "undefined");
    }
    node.is("Literal") && node.get("value") == Value::Null && operator.len() == 2
}

fn edits_around(context: &Context, call: Node) -> Option<Vec<Edit>> {
    let top = call
        .parent()
        .filter(|parent| parent.is("ChainExpression"))
        .unwrap_or(call);
    if outer_of(call) != top {
        return None;
    }
    let parent = top.parent()?;
    let operator = parent.text("operator").unwrap_or_default();
    if parent.is("BinaryExpression") && EQUALITY.contains(&operator.as_ref()) {
        let on_left = parent.node("left") == Some(top);
        let other = parent.node(if on_left { "right" } else { "left" })?;
        if !is_nothing(context, other, &operator) || top.is("ChainExpression") {
            return None;
        }
        return without_comparison(context, parent, &operator, on_left);
    }
    (!parent.is("CallExpression") || is_global_name(context, parent, "Boolean")).then(Vec::new)
}

/// `findBooleanFix`: `find` becomes `some` where no item can be falsy.
pub fn find_boolean_fix(context: &Context, call: Node) -> Option<Vec<Edit>> {
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    let (property, receiver) = (callee.node("property")?, unwrapped(callee.node("object")?));
    let (_, scopes) = context.estree?;
    if call.node("typeArguments").is_some() || starts_from_sized_array(receiver) {
        return None;
    }
    let around = edits_around(context, call)?;
    if !scopes.ask(|types| types.has_never_falsy_items(receiver.start(), receiver.end())) {
        return None;
    }
    let mut edits = vec![Edit::replace(property.start(), property.end(), "some")];
    edits.extend(around);
    Some(edits)
}

fn is_plain_call(call: Node) -> bool {
    !call.flag("optional")
        && call.node("typeArguments").is_none()
        && call
            .node("callee")
            .is_some_and(|callee| callee.is("MemberExpression") && !callee.flag("computed"))
}

/// `mapFlatFix`: `list.map(f).flat()` becomes `list.flatMap(f)` where `f` gives back one type of item.
pub fn map_flat_fix(context: &Context, flat: Node, map: Node) -> Option<Vec<Edit>> {
    let (outer, inner) = (flat.node("callee")?, map.node("callee")?);
    let arguments = map.nodes("arguments");
    let plain = is_plain_call(map)
        && is_plain_call(flat)
        && !outer.flag("optional")
        && outer.node("object") == Some(map)
        && matches!(arguments.len(), 1 | 2)
        && !arguments.iter().any(|argument| argument.is("SpreadElement"));
    let dotted = matches!(token_char_after(context, map.end()), Some((_, '.')));
    if !plain || !dotted || has_comment_in(context, map.end(), flat.end()) {
        return None;
    }
    let (property, receiver) = (inner.node("property")?, inner.node("object")?);
    let (_, scopes) = context.estree?;
    let proven = scopes.ask(|types| {
        types.holds_only_arrays(receiver.start(), receiver.end()) == Some(true)
            && types.has_single_item_type(map.start(), map.end())
    });
    proven.then(|| {
        vec![
            Edit::replace(property.start(), property.end(), "flatMap"),
            Edit::remove(map.end(), flat.end()),
        ]
    })
}

fn is_plain_receiver(chain: &[Node]) -> bool {
    let plain_key = |member: Node| {
        !member.flag("computed")
            || member
                .node("property")
                .is_some_and(|key| key.is("Literal") || key.is("Identifier"))
    };
    chain
        .iter()
        .all(|link| !link.is("MemberExpression") || (!link.flag("optional") && plain_key(*link)))
        && chain
            .last()
            .is_some_and(|base| base.is("Identifier") || base.is("ThisExpression"))
}

/// `lengthCheckFix`: `list.length > 0 && list.some(f)` becomes `list.some(f)` where reading the list runs no code.
pub fn length_check_fix(context: &Context, logical: Node, receiver: Node) -> Option<Vec<Edit>> {
    let chain = member_chain(receiver);
    if !is_plain_receiver(&chain) || has_comment_in(context, logical.start(), logical.end()) {
        return None;
    }
    let (_, scopes) = context.estree?;
    let names = chain
        .iter()
        .filter_map(|link| link.is("MemberExpression").then(|| link.node("property")).flatten());
    let names: Vec<Node> = names.collect();
    let proven = scopes.ask(|types| {
        types.holds_only_arrays(receiver.start(), receiver.end()) == Some(true)
            && !names.iter().any(|name| types.may_be_accessor(name.start(), name.end()))
    });
    let right = logical.node("right")?;
    proven.then(|| vec![Edit::replace(logical.start(), logical.end(), text_of(context, right))])
}
