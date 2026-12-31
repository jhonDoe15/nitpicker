//! AA_ASSERTION_OF_ARGUMENTS, measured on test code: the condition of an `assert`, not its message, in a public
//! method or constructor of a class that is public in its class file compares a parameter, tests a boolean one, or
//! hands one to a call as an argument (string concatenation and boxing included). Reading from the parameter, as in
//! `a.isEmpty()`, `a.length` or `a[0]`, calculating with it or testing it with `instanceof` does not count, nor does
//! a lambda or an anonymous class. A parameter the method assigned before is no parameter any more; a local that only
//! ever held one is, a pattern variable bound to one too. Casts, boxing and unboxing keep it. Priority 3, once per
//! method and line.
//!
//! SpotBugs takes `this` for a parameter too, as in `assert track(this)`; the hardened engine does not.
use super::super::attributes::compiled_public;
use super::super::idioms::Compiled;
use super::super::taint::lines::{after, line};
use super::super::{Context, hardened, place};
use super::{inside, operand};
use crate::engine::source::{ancestor, children, named_children, parent};
use crate::java::helpers::{arguments, has_modifier};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::scope::TYPE_DECLARATIONS;
use tree_sitter::Node;

pub const PATTERN: &str = "AA_ASSERTION_OF_ARGUMENTS";
const COMPARES: &[&str] = &["==", "!=", "<", "<=", ">", ">="];
const LOOPS: &[&str] = &[
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
];
const UNBOXES: &[(&str, &str)] = &[
    ("java.lang.Integer", "intValue"),
    ("java.lang.Long", "longValue"),
    ("java.lang.Short", "shortValue"),
    ("java.lang.Byte", "byteValue"),
    ("java.lang.Character", "charValue"),
    ("java.lang.Boolean", "booleanValue"),
    ("java.lang.Float", "floatValue"),
    ("java.lang.Double", "doubleValue"),
];
const DEPTH: usize = 8;

struct Method<'c, 'a> {
    context: &'c Context<'a>,
    parameters: Vec<&'c str>,
    /// Each store to a plain name: the name, where it ends and the value it gets, if that is a value on its own.
    stores: Vec<(&'c str, Node<'a>, Option<Node<'a>>)>,
}

impl<'c, 'a> Method<'c, 'a> {
    fn of(context: &'c Context<'a>, own: &str, method: &Compiled<'a>) -> Self {
        let written = |node: Node<'a>| Some(context.text(node)).filter(|_| node.kind() == "identifier");
        let store = |node: &Node<'a>| {
            let (target, value) = match node.kind() {
                "variable_declarator" => (node.child_by_field_name("name")?, node.child_by_field_name("value")?),
                "assignment_expression" => {
                    let plain = node
                        .child_by_field_name("operator")
                        .is_some_and(|operator| context.text(operator) == "=");
                    let (left, right) = (node.child_by_field_name("left")?, node.child_by_field_name("right")?);
                    return Some((written(left)?, *node, plain.then_some(right)));
                }
                "update_expression" => return Some((written(operand(*node)?)?, *node, None)),
                "instanceof_expression" => (node.child_by_field_name("name")?, node.child_by_field_name("left")?),
                "type_pattern" => {
                    let switch = ancestor(*node, &["switch_expression"])?;
                    let (name, tested) = (*named_children(*node).last()?, switch.child_by_field_name("condition")?);
                    (name, tested)
                }
                _ => return None,
            };
            Some((written(target)?, *node, Some(value)))
        };
        let holder = match method.member.kind() {
            "compact_constructor_declaration" => context.classes.get(own).copied().unwrap_or(method.member),
            _ => method.member,
        };
        let list = holder.child_by_field_name("parameters").map_or_default(children);
        let name = |parameter: Node<'a>| {
            parameter.child_by_field_name("name").or_else(|| {
                let declarator = children(parameter)
                    .into_iter()
                    .find(|part| part.kind() == "variable_declarator")?;
                declarator.child_by_field_name("name")
            })
        };
        Method {
            context,
            parameters: list
                .into_iter()
                .filter_map(name)
                .map(|name| context.text(name))
                .collect(),
            stores: method.nodes.iter().filter_map(store).collect(),
        }
    }

    /// Whether a value is a parameter as the method got it.
    fn given(&self, value: Node<'a>, depth: usize) -> bool {
        let value = unwrap(value);
        let next = |field: &str| {
            let inner = value.child_by_field_name(field);
            depth < DEPTH && inner.is_some_and(|inner| self.given(inner, depth + 1))
        };
        match value.kind() {
            "this" => !hardened(),
            "cast_expression" => next("value"),
            "assignment_expression" => next("right"),
            "method_invocation" => self.unboxes(value) && next("object"),
            "identifier" => {
                let name = self.context.text(value);
                let resolver = self.context.resolver;
                let local = match resolver.binding(value, name) {
                    Some(Binding::Local(_)) => true,
                    Some(Binding::Field(..)) => resolver.surely_pattern(value, name),
                    None => resolver.pattern_named_before(value, name),
                };
                local && depth < DEPTH && self.kept(value, name, depth)
            }
            _ => false,
        }
    }

    fn kept(&self, usage: Node<'a>, name: &str, depth: usize) -> bool {
        let around = ancestor(usage, LOOPS);
        let looped = |store: Node| {
            let mut at = around;
            while let Some(outer) = at {
                if outer.start_byte() <= store.start_byte() && store.end_byte() <= outer.end_byte() {
                    return true;
                }
                at = ancestor(outer, LOOPS);
            }
            false
        };
        let mut before = self
            .stores
            .iter()
            .filter(|(target, store, _)| *target == name && (store.end_byte() <= usage.start_byte() || looped(*store)));
        let first = before.next();
        match (self.parameters.contains(&name), first) {
            (true, first) => first.is_none(),
            (false, Some((_, _, Some(value)))) => before.next().is_none() && self.given(*value, depth + 1),
            _ => false,
        }
    }

    fn unboxes(&self, call: Node<'a>) -> bool {
        let name = call.child_by_field_name("name").map(|name| self.context.text(name));
        let kind = call
            .child_by_field_name("object")
            .and_then(|object| self.context.resolver.type_of(object));
        kind.is_some_and(|kind| {
            UNBOXES
                .iter()
                .any(|(boxed, unboxes)| kind.name() == *boxed && name == Some(*unboxes))
        })
    }

    /// Whether a call gets a parameter as an argument of its own, not packed into the array of a varargs call.
    fn handed(&self, call: Node<'a>) -> bool {
        let given = arguments(call);
        let resolver = self.context.resolver;
        let resolved = match call.kind() {
            "method_invocation" => resolver.resolve_call(call),
            _ => resolver.resolve_constructor(call),
        };
        let packed = resolved
            .filter(|resolved| resolved.method.varargs)
            .and_then(|resolved| {
                let last = resolved.method.parameters.len().checked_sub(1)?;
                let whole =
                    given.len() == last + 1 && resolver.type_of(given[last]).is_some_and(|kind| kind.fills_varargs());
                (!whole).then_some(last)
            });
        let own = &given[..packed.unwrap_or(given.len()).min(given.len())];
        own.iter().any(|argument| self.given(*argument, 0))
    }

    fn sides_given(&self, node: Node<'a>) -> bool {
        ["left", "right"]
            .iter()
            .filter_map(|side| node.child_by_field_name(side))
            .any(|side| self.given(side, 0))
    }

    /// The line on which a node of the condition uses a parameter in a way that counts.
    fn validates(&self, node: Node<'a>, condition: Node<'a>) -> Option<usize> {
        let context = self.context;
        match node.kind() {
            "method_invocation" | "object_creation_expression" if self.handed(node) => Some(line(context, node)),
            "binary_expression" => {
                let operator = context.text(node.child_by_field_name("operator")?);
                let joins = operator == "+" && is_string(context, node);
                ((joins || COMPARES.contains(&operator)) && self.sides_given(node)).then(|| after(context, node))
            }
            _ if tested(context, node, condition) && self.given(node, 0) => Some(after(context, node)),
            _ => None,
        }
    }
}

fn is_string(context: &Context, node: Node) -> bool {
    let kind = context.resolver.type_of(node);
    kind.is_some_and(|kind| kind.name() == "java.lang.String")
}

/// Whether the condition branches on the value of a node itself.
fn tested(context: &Context, node: Node, condition: Node) -> bool {
    let mut at = node;
    while at.id() != condition.id() {
        let Some(above) = parent(at) else { return false };
        let operator = above
            .child_by_field_name("operator")
            .map(|operator| context.text(operator));
        let passes = match above.kind() {
            "parenthesized_expression" | "ternary_expression" => true,
            "unary_expression" => operator == Some("!"),
            "binary_expression" => matches!(operator, Some("&&" | "||")),
            _ => false,
        };
        if !passes {
            return false;
        }
        at = above;
    }
    node.kind() != "parenthesized_expression"
}

fn public(context: &Context, own: &str, class: Node, method: &Compiled) -> bool {
    let index = context.resolver.index;
    let interface = class.kind() == "interface_declaration";
    let open = has_modifier(method.member, "public") || (interface && !has_modifier(method.member, "private"));
    open && !method.lambda
        && method.member.id() != class.id()
        && TYPE_DECLARATIONS.contains(&class.kind())
        && index.get(own).is_some_and(|info| compiled_public(index, info))
}

pub fn check<'a>(context: &Context<'a>, own: &str, class: Node<'a>, method: &Compiled<'a>, conditions: &[Node<'a>]) {
    if !context.wants(&[PATTERN]) || !public(context, own, class, method) {
        return;
    }
    let known = Method::of(context, own, method);
    let label = &method.label;
    let mut lines = Vec::new();
    for condition in conditions {
        for node in inside(method, *condition) {
            let Some(at) = known.validates(node, *condition).filter(|at| !lines.contains(at)) else {
                continue;
            };
            lines.push(at);
            let message = format!(
                "Assertion validates method argument at {label}. If assertions are disabled, there won't be any \
                 argument validation."
            );
            context.report_listed(
                PATTERN,
                node,
                at,
                message,
                place::function(label),
                3,
                vec![label.clone()],
            );
        }
    }
}
