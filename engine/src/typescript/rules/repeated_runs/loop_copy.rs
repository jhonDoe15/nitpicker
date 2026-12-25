//! `no-loop-invariant-copy`: a full copy of a value that does not change in a loop, stored on every pass of it.
//! Ported from `no-loop-invariant-copy.mts`.
use super::copy_forms::{copied_source, is_stored};
use super::invariance::{invariant_in, is_plain_path, open_repeat};
use super::{member_name, some_node};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::variable_of;
use crate::typescript::rules::support::scope::Scopes;
use crate::typescript::rules::support::view::Node;

const RULE: &str = "no-loop-invariant-copy";
const MUTATORS: &[&str] = &[
    "add",
    "clear",
    "copyWithin",
    "delete",
    "fill",
    "pop",
    "push",
    "reverse",
    "set",
    "shift",
    "sort",
    "splice",
    "unshift",
];
const LITERALS: &[&str] = &["ArrayExpression", "ObjectExpression", "Literal", "TemplateLiteral"];
const COPIES: &[&str] = &["ArrayExpression", "ObjectExpression", "NewExpression", "CallExpression"];

fn message(copy: &str, source: &str) -> String {
    format!(
        "`{copy}` stores a new full copy of `{source}` on every pass of this loop or callback, although `{source}` does not change in it, \
         so memory grows with the number of passes times its size. Share one read-only value (a `readonly` array, one copy made before \
         the loop) instead. The cost only matters when both the loop and `{source}` can be large."
    )
}

fn is_literal_source(scopes: &Scopes, source: Node) -> bool {
    if !source.is("Identifier") {
        return false;
    }
    let definition = variable_of(scopes, source).and_then(|symbol| scopes.defs(symbol).into_iter().next());
    definition.is_some_and(|definition| {
        definition.node.is("VariableDeclarator")
            && definition
                .node
                .node("init")
                .is_some_and(|init| LITERALS.contains(&init.kind()))
    })
}

fn mutated_inside(text: &str, source: Node, repeat: Node) -> bool {
    let of = |node: Node| &text[node.start() as usize..node.end() as usize];
    let wanted = of(source);
    some_node(repeat, &mut |node| {
        if !node.is("CallExpression") && !node.is("NewExpression") {
            return false;
        }
        let handed = node
            .nodes("arguments")
            .into_iter()
            .any(|argument| argument.start() != source.start() && of(argument) == wanted);
        let callee = node.node("callee").filter(|callee| callee.is("MemberExpression"));
        let mutates = callee.is_some_and(|callee| {
            MUTATORS.contains(&member_name(callee).unwrap_or_default().as_str())
                && callee.node("object").is_some_and(|object| of(object) == wanted)
        });
        handed || mutates
    })
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let text = context.file.text;
    let mut found = Vec::new();
    for node in view.nodes().filter(|node| COPIES.contains(&node.kind())) {
        let Some(source) = copied_source(node) else { continue };
        let Some(repeat) = open_repeat(node) else { continue };
        if is_plain_path(source)
            && !is_literal_source(scopes, source)
            && invariant_in(scopes, source, repeat.node)
            && !mutated_inside(text, source, repeat.node)
            && is_stored(node, repeat.node)
        {
            let of = |node: Node| &text[node.start() as usize..node.end() as usize];
            found.push((node, message(of(node), of(source))));
        }
    }
    for (node, message) in found {
        context.report_range(RULE, node.start(), Some(node.end()), message);
    }
}
