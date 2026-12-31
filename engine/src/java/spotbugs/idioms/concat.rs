//! SBSC_USE_STRINGBUFFER_CONCATENATION (StringConcatenation): a local `String` that a loop keeps appending to with
//! `+`. What SpotBugs sees depends on how javac compiled the concatenation, so the target release decides:
//! - Before Java 9 javac writes a `StringBuilder` chain, and every concatenation whose first operand is the local
//!   is reported, constants or not (`s += 'c'`, `s = s + x + ","`).
//! - From Java 9 on it writes one `invokedynamic`, with each constant folded into its recipe, so only a
//!   concatenation of variables alone is reported (`s += x`, `s = s + i`).
//!
//! A local that is not the first operand (`s = x + s`, `s = "[" + s + "]"`), a field and `s.concat(x)` are never
//! reported. A chain written out by hand, `s = new StringBuilder(s).append(x).toString()` or `s = new
//! StringBuilder().append(s).append(x).toString()` (or `StringBuffer`), is what javac writes before Java 9 and is
//! reported in every release, constants or not, when the local is what it starts with. One finding per method at
//! priority 2: the first concatenation in code order for the new form, the last one for the `StringBuilder` form. The
//! release is `--release`, else `--source`, else the JDK's.
use super::super::observed::observed;
use super::super::{Context, place};
use super::Compiled;
use crate::engine::source::parent;
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const PATTERN: &str = "SBSC_USE_STRINGBUFFER_CONCATENATION";
/// The first release whose javac writes `invokedynamic` for string concatenation.
const INDY: u32 = 9;

fn is_string(kind: Option<Type>) -> bool {
    matches!(kind.map(|kind| kind.erased()), Some(Type::Class(name, _)) if name == "java.lang.String")
}

/// The operands javac collects from a string `+` chain, left to right.
pub(in crate::java::spotbugs) fn operands<'a>(context: &Context<'a>, node: Node<'a>, out: &mut Vec<Node<'a>>) {
    let node = unwrap(node);
    let plus = node.kind() == "binary_expression"
        && node
            .child_by_field_name("operator")
            .is_some_and(|operator| context.text(operator) == "+");
    if let (true, Some(left), Some(right)) = (
        plus && is_string(observed(context, node)),
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
    ) {
        operands(context, left, out);
        operands(context, right, out);
    } else {
        out.push(node);
    }
}

/// Whether javac folds the operand into the constant part of the concatenation.
pub(in crate::java::spotbugs) fn constant(context: &Context, node: Node) -> bool {
    matches!(
        node.kind(),
        "string_literal"
            | "character_literal"
            | "true"
            | "false"
            | "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal"
            | "decimal_floating_point_literal"
            | "hex_floating_point_literal"
    ) || context.resolver.constant_string(node).is_some()
        || context.resolver.constant_field(node)
}

/// Whether the node runs again with each pass of a loop of the same method: it is in a loop's body, test or update,
/// not in its one-time initializer, and no lambda or class body lies between.
fn in_loop(node: Node, member: Node) -> bool {
    let mut below = node;
    let mut current = parent(node);
    while let Some(at) = current {
        if at.id() == member.id() || matches!(at.kind(), "lambda_expression" | "class_body") {
            return false;
        }
        match at.kind() {
            "while_statement" | "do_statement" | "enhanced_for_statement" => return true,
            "for_statement"
                if !at
                    .children_by_field_name("init", &mut at.walk())
                    .any(|init| init.id() == below.id()) =>
            {
                return true;
            }
            _ => {}
        }
        below = at;
        current = parent(at);
    }
    false
}

/// The assignment that appends to a local `String`, when SpotBugs reports it for this release.
fn appends<'a>(context: &Context<'a>, node: Node<'a>, indy: bool) -> bool {
    if node.kind() != "assignment_expression" {
        return false;
    }
    let (Some(left), Some(right), Some(operator)) = (
        node.child_by_field_name("left"),
        node.child_by_field_name("right"),
        node.child_by_field_name("operator"),
    ) else {
        return false;
    };
    let compound = match context.text(operator) {
        "+=" => true,
        "=" => false,
        _ => return false,
    };
    if left.kind() != "identifier"
        || !matches!(
            context.resolver.binding(left, context.text(left)),
            Some(Binding::Local(Some(kind))) if is_string(Some(kind.clone()))
        )
    {
        return false;
    }
    if !compound && written_out(context, right, context.text(left)) {
        return true;
    }
    let mut parts = Vec::new();
    operands(context, right, &mut parts);
    if compound {
        parts.insert(0, left);
    }
    let first_is_local = parts.first().is_some_and(|first| {
        first.kind() == "identifier"
            && context.text(*first) == context.text(left)
            && (compound
                || context
                    .resolver
                    .binding(*first, context.text(*first))
                    .is_some_and(|bound| matches!(bound, Binding::Local(_))))
    });
    parts.len() >= 2 && first_is_local && !(indy && parts.iter().any(|part| constant(context, *part)))
}

/// `new StringBuilder(name).append(..)...toString()` or `new StringBuilder().append(name).append(..)...toString()`,
/// also with `StringBuffer`: a builder chain that starts with the local and appends something to it. A `reverse()`
/// anywhere in the chain does not change that, as SpotBugs 4.9.8 reports; `insert` is not an append to it.
fn written_out(context: &Context, right: Node, name: &str) -> bool {
    fn arguments(node: Node) -> Vec<Node> {
        node.child_by_field_name("arguments")
            .map_or_default(crate::engine::source::named_children)
    }
    let call = unwrap(right);
    let named = |call: Node, wanted: &str| {
        call.kind() == "method_invocation"
            && call
                .child_by_field_name("name")
                .is_some_and(|called| context.text(called) == wanted)
    };
    if !named(call, "toString") || !arguments(call).is_empty() {
        return false;
    }
    let mut appended = Vec::new();
    let mut at = call.child_by_field_name("object").map(unwrap);
    let reversed = |call: Node| named(call, "reverse") && arguments(call).is_empty();
    while let Some(inner) = at.filter(|inner| named(*inner, "append") || reversed(*inner)) {
        if !reversed(inner) {
            let [argument] = arguments(inner)[..] else { return false };
            appended.push(unwrap(argument));
        }
        at = inner.child_by_field_name("object").map(unwrap);
    }
    let Some(creation) = at.filter(|creation| creation.kind() == "object_creation_expression") else {
        return false;
    };
    let builder = matches!(
        context.resolver.type_of(creation).map(|kind| kind.erased()),
        Some(Type::Class(class, _)) if class == "java.lang.StringBuilder" || class == "java.lang.StringBuffer"
    );
    appended.reverse();
    let seed = arguments(creation);
    let local = |node: Node| node.kind() == "identifier" && context.text(node) == name;
    let starts = match seed[..] {
        [seed] => local(unwrap(seed)) && !appended.is_empty(),
        [] => appended.first().is_some_and(|first| local(*first)) && appended.len() >= 2,
        _ => false,
    };
    builder && starts
}

pub fn check<'a>(context: &Context<'a>, methods: &[Compiled<'a>]) {
    if !context.wants(&[PATTERN]) {
        return;
    }
    let indy = context.resolver.index.source_level >= INDY;
    for method in methods {
        let mut found = method
            .nodes
            .iter()
            .copied()
            .filter(|node| appends(context, *node, indy) && in_loop(*node, method.member));
        let Some(chosen) = (if indy { found.next() } else { found.last() }) else {
            continue;
        };
        let line = context.line(chosen);
        let message = format!("{} concatenates strings using + in a loop", method.label);
        context.report_listed(
            PATTERN,
            chosen,
            line,
            message,
            place::function(&method.label),
            2,
            vec![method.label.clone()],
        );
    }
}
