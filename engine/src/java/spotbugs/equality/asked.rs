//! The calls SpotBugs takes as the comparison an `equals(Object)` makes, so that it is not unusual.
use super::super::Context;
use super::super::fields::field_key;
use super::equals::is;
use super::hashcode::trivial::only_value;
use super::unusual::Equals;
use crate::engine::source::Up;
use crate::java::helpers::arguments;
use crate::java::types::expr::{Call, unwrap};
use crate::java::types::model::{OBJECT, Type, flag};
use tree_sitter::Node;

const BUILDERS: &[&str] = &[
    "org.apache.commons.lang.builder.EqualsBuilder",
    "org.apache.commons.lang3.builder.EqualsBuilder",
];

fn uncast(node: Node<'_>) -> Node<'_> {
    let mut node = unwrap(node);
    while let Some(value) = node
        .child_by_field_name("value")
        .filter(|_| node.kind() == "cast_expression")
    {
        node = unwrap(value);
    }
    node
}

fn truth(call: &Call) -> bool {
    matches!(call.method.returns, Type::Primitive("boolean"))
}

fn is_instance(context: &Context, (class, name): &(String, String)) -> bool {
    let known = context.resolver.index.field(class, name);
    known.is_some_and(|(_, field)| field.flags & flag::STATIC == 0)
}

impl<'t> Equals<'_, '_, 't> {
    /// Whether the code asks `super.equals`, exactly one other method named after `equals`, or a method that gets this
    /// object and the argument. javac calls `equals` for every string a `switch` lists.
    pub fn compares_elsewhere(&self) -> bool {
        let asked = |node: &&Node<'t>| match node.kind() {
            "method_invocation" => self.named_equals(**node),
            "string_literal" => node.up().is_some_and(|holder| holder.kind() == "switch_label"),
            _ => false,
        };
        self.asks_super()
            || self.body.nodes.iter().filter(asked).count() == 1
            || self.any(|node| self.gets_both(node) || self.builds(node))
            || self.asks_field()
    }

    /// The method a call runs when it takes so many arguments, the last one an `Object`, or an array
    /// of them for a static method.
    fn takes_object_last(&self, node: Node, counts: std::ops::RangeInclusive<usize>) -> Option<Call> {
        if node.kind() != "method_invocation" {
            return None;
        }
        self.body.context.resolver.resolve_call(node).filter(|call| {
            let last = call.method.parameters.last();
            let object = |kind: &Type| match kind.erased() {
                Type::Array(element) => call.method.is_static && is(&element, OBJECT),
                plain => is(&plain, OBJECT),
            };
            counts.contains(&call.method.parameters.len()) && last.is_some_and(object)
        })
    }

    /// A call or `new` of the `EqualsBuilder` of Apache Commons Lang.
    fn builds(&self, node: Node) -> bool {
        let resolver = &self.body.context.resolver;
        let call = match node.kind() {
            "method_invocation" => resolver.resolve_call(node),
            "object_creation_expression" => resolver.resolve_constructor(node),
            _ => None,
        };
        call.is_some_and(|call| BUILDERS.contains(&call.declaring.as_str()))
    }

    fn named_equals(&self, node: Node) -> bool {
        self.takes_object_last(node, 1..=usize::MAX).is_some_and(|call| {
            let alone = call.method.is_static || call.method.parameters.len() == 1;
            alone && truth(&call) && call.method.name.to_lowercase().contains("equals")
        })
    }

    /// A static `boolean` method or `Comparator.compare` with this object and the argument, either way round.
    fn gets_both(&self, node: Node<'t>) -> bool {
        let [one, two] = arguments(node)[..] else { return false };
        let both = |one: Node<'t>, two: Node<'t>| {
            uncast(one).kind() == "this" && self.body.context.text(uncast(two)) == self.parameter
        };
        (both(one, two) || both(two, one))
            && self.takes_object_last(node, 2..=2).is_some_and(|call| {
                let compares = call.method.name == "compare" && !call.method.is_static;
                compares || (call.method.is_static && truth(&call))
            })
    }

    /// Whether the code only returns what one method says that gets a field and one argument.
    fn asks_field(&self) -> bool {
        let Some(node) = only_value(self.code).filter(|node| node.kind() == "method_invocation") else {
            return false;
        };
        let resolver = &self.body.context.resolver;
        let Some(call) = resolver.resolve_call(node) else {
            return false;
        };
        let mut given = arguments(node);
        if !truth(&call) || given.len() != call.method.parameters.len() {
            return false;
        }
        let field = if call.method.is_static {
            (!given.is_empty()).then(|| given.remove(0))
        } else {
            node.child_by_field_name("object")
        };
        let [argument] = given[..] else { return false };
        let short = matches!(unwrap(argument).kind(), "this" | "null_literal" | "true" | "false")
            || self.body.context.text(unwrap(argument)) == self.parameter;
        short && field.is_some_and(|field| self.instance_field(unwrap(field)))
    }

    fn instance_field(&self, node: Node) -> bool {
        let context = self.body.context;
        let named = match node.kind() {
            "identifier" => true,
            "field_access" => node
                .child_by_field_name("object")
                .is_some_and(|object| object.kind() == "this"),
            _ => false,
        };
        named && field_key(context, node).is_some_and(|field| is_instance(context, &field))
    }
}
