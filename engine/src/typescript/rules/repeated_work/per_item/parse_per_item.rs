//! `no-repeated-parse-per-item`: a shared text field of every item parsed again instead of once per value. Ported
//! from `no-repeated-parse-per-item.mts`.
use super::parsers::{local_function, parser_verdict};
use crate::typescript::rules::Context;
use crate::typescript::rules::repeated_runs::invariance::{Repeat, open_repeat};
use crate::typescript::rules::repeated_runs::member_name;
use crate::typescript::rules::repeated_work::{first_def, reads_memo, text_of};
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-repeated-parse-per-item";
const SHARED_FIELDS: &[&str] = &["category", "code", "kind", "message", "rule", "ruleId", "tool", "type"];

fn shared_field(scopes: &Scopes, node: Node, repeat: Repeat) -> Option<String> {
    let object = node
        .node("object")
        .filter(|object| node.is("MemberExpression") && !node.flag("computed") && object.is("Identifier"))?;
    let name = member_name(node).filter(|name| SHARED_FIELDS.contains(&name.as_str()))?;
    let local = first_def(scopes, object).is_some_and(|definition| repeat.node.contains(definition.name));
    local.then_some(name)
}

/// One step of a chain of parses: whether it parses, and its sole argument.
fn parse_step<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Option<(bool, Node<'s>)> {
    let function = local_function(scopes, call.node("callee")?)?;
    let arguments = call.list("arguments");
    let [Some(argument)] = arguments.as_slice() else {
        return None;
    };
    let verdict = parser_verdict(scopes, function);
    verdict.pure.then_some((verdict.parses, *argument))
}

/// `parseChain`: nested parse calls, whether any of them parses, and the input of the innermost.
fn parse_chain<'s>(scopes: &Scopes<'_, 's>, call: Node<'s>) -> Option<(bool, Node<'s>)> {
    let mut current = call;
    let mut parses = false;
    loop {
        let (step_parses, argument) = parse_step(scopes, current)?;
        parses |= step_parses;
        if !argument.is("CallExpression") {
            return Some((parses, argument));
        }
        current = argument;
    }
}

fn is_outermost(scopes: &Scopes, call: Node) -> bool {
    let Some(parent) = call.parent() else { return true };
    !parent.is("CallExpression")
        || parent.list("arguments").first().copied().flatten() != Some(call)
        || parse_chain(scopes, parent).is_none()
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for call in view.nodes().filter(|node| node.is("CallExpression")) {
        let Some(repeat) = open_repeat(call) else { continue };
        if !is_outermost(scopes, call) {
            continue;
        }
        let field = parse_chain(scopes, call)
            .filter(|(parses, _)| *parses)
            .and_then(|(_, input)| shared_field(scopes, input, repeat));
        let Some(field) = field else { continue };
        let input = call.list("arguments").first().copied().flatten();
        let memo = input.is_some_and(|input| {
            let wanted = text_of(text, input);
            reads_memo(repeat.node, &mut |key| text_of(text, key) == wanted)
        });
        if !memo {
            let callee = call.node("callee").map_or("", |callee| text_of(text, callee));
            found.push((call, format!(
                "`{callee}` parses the `{field}` of every item again, although items usually share a handful of values of `{field}`, \
                 and each item keeps its own copy of the result. Parse each distinct value once and share the result: keep a `Map` \
                 from the value to its parse for the length of the loop."
            )));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
