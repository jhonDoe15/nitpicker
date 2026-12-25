//! `no-filtered-positional-pairing`: a filtered list paired by position with a list not filtered the same way.
//! Ported from `no-filtered-positional-pairing.mts`.
use super::filled::uneven_side;
use super::filtered::aligned::{is_mapped_from, is_sequence_equality};
use super::filtered::is_dealt_from_pool;
use super::positional::{counted_loop, indexed_lists};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::is_plain_path;
use crate::typescript::rules::repeated_runs::{called_member, is_function, member_name};
use crate::typescript::rules::repeated_work::{plain, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-filtered-positional-pairing";
const PAIRING_STEPS: &[&str] = &["every", "flatMap", "forEach", "map", "some"];

fn callback_pairing<'s>(scopes: &Scopes<'_, 's>, text: &str, call: Node<'s>) -> Option<Node<'s>> {
    let member = called_member(call)
        .filter(|member| PAIRING_STEPS.contains(&member_name(*member).unwrap_or_default().as_str()))?;
    let callback = call
        .list("arguments")
        .first()
        .copied()
        .flatten()
        .filter(|callback| is_function(*callback))?;
    let index = callback
        .list("params")
        .get(1)
        .copied()
        .flatten()
        .filter(|index| index.is("Identifier"))?;
    let receiver = plain(member.node("object")?);
    let name = index.name()?;
    indexed_lists(scopes, text, &name, callback)
        .into_iter()
        .find_map(|other| {
            let dealt = || is_dealt_from_pool(scopes, text, receiver, other);
            uneven_side(scopes, text, [receiver, other], &[other], call).filter(|_| {
                text_of(text, other) != text_of(text, receiver)
                    && !dealt()
                    && !is_mapped_from(scopes, other, receiver, 0)
                    && !is_sequence_equality(text, call, other)
            })
        })
}

pub fn callee_name_of(callee: Node) -> Option<String> {
    if callee.is("Identifier") {
        return callee.name().map(|name| name.into_owned());
    }
    let property = callee
        .node("property")
        .filter(|_| callee.is("MemberExpression") && !callee.flag("computed"))?;
    property.name().map(|name| name.into_owned())
}

fn zip_pairing<'s>(scopes: &Scopes<'_, 's>, text: &str, call: Node<'s>) -> Option<Node<'s>> {
    let arguments = call.list("arguments");
    let (Some(Some(first)), Some(Some(second))) = (arguments.first().copied(), arguments.get(1).copied()) else {
        return None;
    };
    if callee_name_of(call.node("callee")?).as_deref() != Some("zip") {
        return None;
    }
    uneven_side(scopes, text, [first, second], &[], call)
}

fn loop_pairing<'s>(scopes: &Scopes<'_, 's>, text: &str, lp: Node<'s>) -> Option<Node<'s>> {
    let (index, bound) = counted_loop(lp)?;
    if !is_plain_path(bound) {
        return None;
    }
    let lists = indexed_lists(scopes, text, &index, lp);
    for (position, first) in lists.iter().enumerate() {
        for second in &lists[position + 1..] {
            if let Some(side) = uneven_side(scopes, text, [*first, *second], &[*first, *second], lp) {
                return Some(side);
            }
        }
    }
    None
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for node in view.nodes() {
        let pairing = match node.kind() {
            "CallExpression" => callback_pairing(scopes, text, node).or_else(|| zip_pairing(scopes, text, node)),
            "ForStatement" => loop_pairing(scopes, text, node),
            _ => None,
        };
        if let Some(filtered) = pairing {
            let message = format!(
                "`{}` leaves out entries (by a filter, or by a loop that skips some) before it is paired by position with another \
                 list that does not leave out the same ones, so after the first of them the positions no longer line up. Pair first \
                 and filter the pairs, or keep a placeholder for what is left out.",
                text_of(text, filtered)
            );
            found.push((node, message));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
