//! The reference comparisons other than of two `Boolean` objects: two strings (ES_COMPARING_STRINGS_WITH_EQ,
//! ES_COMPARING_PARAMETER_STRING_WITH_EQ), a boxed number or character (RC_REF_COMPARISON, or
//! RC_REF_COMPARISON_BAD_PRACTICE with a static final field declared with a boxed type), two types no value can
//! share (EC_UNRELATED_TYPES_USING_POINTER_EQUALITY), and `equals(null)` (EC_NULL_ARG). Every comparison is its own
//! finding, placed where the `Boolean` one is; comparisons of one method with the same pattern, priority and notes
//! are one finding, on the first one's line.
use super::pairs::{BOXED_PATTERN, CONSTANT_PATTERN, UNRELATED_PATTERN, shown};
use super::values::{Hit, Note};
use super::{Context, lines, names, place, reach};
use crate::engine::source::named_children;
use crate::java::types::expr::unwrap;
use crate::java::types::model::{Type, flag};
use crate::java::types::scope::enclosing_types;
use tree_sitter::Node;

const NULL_ARGUMENT: &str = "EC_NULL_ARG";
pub const PATTERNS: &[&str] = &[
    super::kinds::STRINGS,
    super::kinds::PARAMETER,
    BOXED_PATTERN,
    CONSTANT_PATTERN,
    UNRELATED_PATTERN,
    NULL_ARGUMENT,
];

/// Whether a comparison of values of these declared types may be one of these patterns: not two values of one
/// class that has no subclasses.
pub fn may_report(context: &Context, left: Option<&Type>, right: Option<&Type>) -> bool {
    let reference = |kind: Option<&Type>| matches!(kind, Some(Type::Class(..) | Type::Array(_) | Type::Variable(_)));
    if !reference(left) || !reference(right) {
        return false;
    }
    match (left, right) {
        (Some(Type::Class(one, _)), Some(Type::Class(two, _))) if one == two => {
            let open = context
                .resolver
                .index
                .get(one)
                .is_none_or(|info| info.flags & (flag::FINAL | flag::ENUM | flag::RECORD) == 0);
            open || one == super::values::STRING || super::pairs::BOXES.contains(&one.as_str())
        }
        _ => true,
    }
}

fn message(hit: &Hit, context: &Context, own: &str, label: &str) -> Option<(&'static str, String, u8, Vec<String>)> {
    Some(match hit {
        Hit::Boolean => return None,
        Hit::Strings(pattern, priority) => {
            let what = if *pattern == super::kinds::PARAMETER {
                "String parameter"
            } else {
                "String objects"
            };
            (
                *pattern,
                format!("Comparison of {what} using == or != in {label}"),
                *priority,
                vec![label.to_string()],
            )
        }
        Hit::Boxed(kind) => {
            let named = shown(context, kind, own);
            (
                BOXED_PATTERN,
                format!("Suspicious comparison of {named} references in {label}"),
                1,
                vec![named, label.to_string()],
            )
        }
        Hit::Constant(kind) => {
            let named = shown(context, kind, own);
            (
                CONSTANT_PATTERN,
                format!("Suspicious comparison of a {named} reference to constant in {label}"),
                2,
                vec![named, label.to_string()],
            )
        }
        Hit::Unrelated(priority, right, left) => {
            let (right, left) = (shown(context, right, own), shown(context, left, own));
            let text = format!("Using pointer equality to compare a {right} with a {left} in {label}");
            (UNRELATED_PATTERN, text, *priority, vec![right, left, label.to_string()])
        }
    })
}

pub fn report(context: &Context, mut found: Vec<(Node, Vec<Note>, Hit)>) {
    super::visits::sort(context, &mut found, |(node, _, _)| *node);
    let mut seen = std::collections::HashSet::new();
    for (node, notes, hit) in found {
        let Some(class) = enclosing_types(context.resolver.scope, node).into_iter().next() else {
            continue;
        };
        let own = names::binary(context, &class);
        let line = lines::line(context, node);
        for label in labels(context, node, &own) {
            let Some((pattern, text, priority, arguments)) = message(&hit, context, &own, &label) else {
                continue;
            };
            if !context.wants(&[pattern]) || !seen.insert((pattern, priority, label.clone(), notes.clone())) {
                continue;
            }
            let found = super::place_of(&own, &label, &notes);
            context.report_listed(pattern, node, line, text, found, priority, arguments);
        }
    }
}

pub fn labels(context: &Context, node: Node, own: &str) -> Vec<String> {
    let mut labels = place::methods(context, node);
    if labels.is_empty() {
        labels.extend(super::constant_body(context, node, own));
    }
    labels
}

/// `x.equals(null)`: a call of an instance `equals(Object)` whose one argument is the `null` literal.
pub fn null_arguments(context: &Context) {
    if !context.wants(&[NULL_ARGUMENT]) {
        return;
    }
    let mut calls = Vec::new();
    crate::engine::source::walk(context.file.tree.root_node(), |node| {
        if node.kind() != "method_invocation"
            || node
                .child_by_field_name("name")
                .is_none_or(|name| context.text(name) != "equals")
        {
            return;
        }
        let arguments = node.child_by_field_name("arguments").map_or_default(named_children);
        if !matches!(arguments.as_slice(), [only] if unwrap(*only).kind() == "null_literal") {
            return;
        }
        let Some(found) = context.resolver.resolve_call(node) else {
            return;
        };
        let object = matches!(found.method.parameters.as_slice(), [Type::Class(name, _)] if name == "java.lang.Object");
        if object && !found.method.is_static && !reach::dead(context, node) && !reach::unreached(node) {
            calls.push(node);
        }
    });
    super::visits::sort(context, &mut calls, |node| *node);
    let mut seen = std::collections::HashSet::new();
    for call in calls {
        let Some(class) = enclosing_types(context.resolver.scope, call).into_iter().next() else {
            continue;
        };
        let own = names::binary(context, &class);
        let line = lines::line(context, call);
        for label in labels(context, call, &own)
            .into_iter()
            .filter(|label| seen.insert(label.clone()))
        {
            let text = format!("Call to equals(null) in {label}");
            context.report_listed(
                NULL_ARGUMENT,
                call,
                line,
                text,
                super::place_of(&own, &label, &[]),
                2,
                vec![label.clone()],
            );
        }
    }
}

impl<'a> super::values::Walk<'_, 'a> {
    /// Keeps a call of `equals(Object)` or `Objects.equals(Object, Object)` with the types of what it compares.
    pub fn note_equals(
        &mut self,
        node: Node<'a>,
        found: &crate::java::types::expr::Call,
        held: Option<&super::values::Value>,
        values: &[super::values::Value],
    ) {
        let object = |kind: &Type| matches!(kind, Type::Class(name, _) if name == "java.lang.Object");
        let compared = match (
            found.method.name.as_str(),
            found.method.is_static,
            found.method.parameters.as_slice(),
            values,
        ) {
            ("equals", false, [one], [argument]) if object(one) => (
                held.map_or_else(|| Some(found.receiver.erased()), |held| held.1.clone()),
                argument.1.clone(),
            ),
            ("equals", true, [one, two], [first, second])
                if object(one) && object(two) && found.declaring == "java.util.Objects" =>
            {
                (first.1.clone(), second.1.clone())
            }
            _ => return,
        };
        let boxed = |kind: Option<Type>| match kind {
            Some(Type::Primitive(name)) => super::values::box_of(name).map(Type::class),
            other => other,
        };
        self.equals.push((node, boxed(compared.0), boxed(compared.1)));
    }
}

/// The code a node runs in: its method, lambda or class body.
fn owner(node: Node) -> Option<usize> {
    crate::engine::source::ancestor(
        node,
        &[
            "lambda_expression",
            "method_declaration",
            "constructor_declaration",
            "compact_constructor_declaration",
            "static_initializer",
            "class_body",
        ],
    )
    .map(|owner| owner.id())
}

/// SpotBugs is less sure of a comparison of strings or of boxed values when the method calls `equals` on two
/// values of types that may be equal, one of them of a type compared, after it and not before it.
pub fn after_equals(
    context: &Context,
    comparison: Node,
    hit: &Hit,
    calls: &[(Node, Option<Type>, Option<Type>)],
) -> bool {
    let wanted = |kind: &Option<Type>| match hit {
        Hit::Strings(..) => super::kinds::is_string(kind.as_ref()),
        Hit::Boxed(_) | Hit::Constant(_) => kind
            .as_ref()
            .is_some_and(|kind| super::pairs::BOXES.contains(&kind.name().as_str())),
        _ => false,
    };
    let around = owner(comparison);
    let counted = calls.iter().filter(|(call, one, two)| {
        let related = match (one, two) {
            (Some(one), Some(two)) => super::pairs::related(context, one, two),
            _ => true,
        };
        owner(*call) == around && related && (wanted(one) || wanted(two))
    });
    let starts: Vec<usize> = counted.map(|(call, _, _)| call.start_byte()).collect();
    starts.iter().any(|start| *start > comparison.start_byte())
        && starts.iter().all(|start| *start > comparison.start_byte())
}
