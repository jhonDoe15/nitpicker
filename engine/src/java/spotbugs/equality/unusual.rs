//! Patterns about what an `equals(Object)` tests, each reported on its first line unless said otherwise:
//! - EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC: it tests `instanceof` its own class, over an `equals` of the superclass that
//!   tests `instanceof` the superclass, so the two can disagree. Not when either calls `super.equals` or the class
//!   compares `getClass()`. A superclass of the JDK counts when it is listed in `testing.txt`.
//! - EQ_GETCLASS_AND_CLASS_CONSTANT, on the line of the test: it compares the argument's class with its own class
//!   literal, so a subclass fails. Not in a `final` class.
//! - EQ_COMPARING_CLASS_NAMES, on the line of the test: it compares the names of classes.
//! - EQ_ALWAYS_TRUE and EQ_ALWAYS_FALSE: its code returns a constant before the first jump, reported on each such
//!   `return`.
//! - EQ_UNUSUAL: none of these and nothing else SpotBugs knows: no test or cast to the class or a supertype, more than
//!   an `==` with `this`, no comparison with `getClass()`, and no call that may do the comparison
//!   (`asked.rs`).
//!
//! Outside `--spotbugs-exact` the first pattern leaves out classes with a `canEqual` method, which makes the two
//! agree, the constant ones an `equals` that also returns something else, and the last one an `equals` that hands
//! its argument to another method of the project or to one that cannot be resolved, or asks `Class.isInstance`.
use super::super::classes::{Shape, lines};
use super::super::dumb::numbers::source::called_place;
use super::super::taint::lines::{after, line as called_line};
use super::super::{Context, hardened, names, place};
use super::equals::{is, methods, shown, takes};
use super::hashcode::{falsy::constants, trivial::like_object};
use super::incompatible::Body;
use crate::engine::source::named_children;
use crate::java::helpers::{arguments, has_modifier};
use crate::java::types::expr::unwrap;
use crate::java::types::model::{OBJECT, Type};
use tree_sitter::Node;

const OVERRIDING: &str = "EQ_OVERRIDING_EQUALS_NOT_SYMMETRIC";
const CONSTANT: &str = "EQ_GETCLASS_AND_CLASS_CONSTANT";
const NAMED: &str = "EQ_COMPARING_CLASS_NAMES";
const TRUE: &str = "EQ_ALWAYS_TRUE";
const FALSE: &str = "EQ_ALWAYS_FALSE";
const UNUSUAL: &str = "EQ_UNUSUAL";
pub const PATTERNS: &[&str] = &[OVERRIDING, CONSTANT, NAMED, TRUE, FALSE, UNUSUAL];

/// One `equals(Object)` with its code.
pub struct Equals<'c, 'a, 't> {
    pub body: Body<'c, 'a, 't>,
    pub code: Node<'t>,
    pub own: &'c str,
    pub parameter: String,
}

fn called<'c>(context: &'c Context, node: Node) -> Option<&'c str> {
    (node.kind() == "method_invocation")
        .then(|| node.child_by_field_name("name").map(|name| context.text(name)))
        .flatten()
}

/// What `x.name()` is called on, unparenthesized; `None` in the second place for a call without a receiver.
fn bare<'t>(context: &Context, node: Node<'t>, name: &str) -> Option<Option<Node<'t>>> {
    let node = unwrap(node);
    (called(context, node) == Some(name) && arguments(node).is_empty())
        .then(|| node.child_by_field_name("object").map(unwrap))
}

fn on_this(receiver: Option<Node>) -> bool {
    receiver.is_none_or(|receiver| matches!(receiver.kind(), "this" | "super"))
}

impl<'c, 'a, 't> Equals<'c, 'a, 't> {
    fn new(context: &'c Context<'a>, own: &'c str, method: Node<'t>) -> Option<Self> {
        let code = method.child_by_field_name("body")?;
        let list = method.child_by_field_name("parameters")?;
        let parameter = named_children(list)
            .into_iter()
            .find(|part| part.kind() == "formal_parameter")?;
        let name = context.text(parameter.child_by_field_name("name")?).to_string();
        let mut nodes = Vec::new();
        super::super::comparators::own_nodes(code, &mut nodes);
        Some(Equals {
            body: Body { context, nodes },
            code,
            own,
            parameter: name,
        })
    }

    fn argument(&self, node: Node<'t>) -> bool {
        self.body.holds(node, &self.parameter, 0)
    }

    pub fn any(&self, test: impl Fn(Node<'t>) -> bool) -> bool {
        self.body.nodes.iter().any(|node| test(*node))
    }

    fn own_type(&self, written: Option<Node>) -> bool {
        written
            .and_then(|written| self.body.context.resolver.type_node(written))
            .is_some_and(|kind| is(&kind, self.own))
    }

    /// `o instanceof Own`, with or without a pattern.
    fn tests(&self) -> bool {
        self.any(|node| {
            let tested = super::incompatible::instance_test(node);
            node.child_by_field_name("left").is_some_and(|left| self.argument(left)) && self.own_type(tested)
        })
    }

    /// An `instanceof` or cast to the class or one of its supertypes.
    fn tests_above(&self) -> bool {
        let resolver = &self.body.context.resolver;
        self.any(|node| {
            let tested = match node.kind() {
                "cast_expression" => node.child_by_field_name("type"),
                "type_pattern" | "record_pattern" => super::incompatible::pattern_type(node),
                _ => super::incompatible::instance_test(node),
            };
            tested
                .and_then(|written| resolver.type_node(written))
                .map(|kind| kind.erased())
                .is_some_and(|kind| match &kind {
                    Type::Class(name, _) if name == OBJECT => node.kind() != "cast_expression",
                    Type::Class(name, _) => resolver.index.is_subtype_seen(self.own, name),
                    _ => false,
                })
        })
    }

    pub fn asks_super(&self) -> bool {
        self.any(|node| {
            called(self.body.context, node) == Some("equals")
                && node
                    .child_by_field_name("object")
                    .is_some_and(|object| object.kind() == "super")
        })
    }

    /// The value of a local where it is read, else the expression itself.
    fn value(&self, node: Node<'t>) -> Node<'t> {
        let node = unwrap(node);
        let name = self.body.context.text(node);
        match self.body.reaching(name, node) {
            Ok(Some(value)) if node.kind() == "identifier" => unwrap(value),
            _ => node,
        }
    }

    /// The two sides of `a == b`, `a != b` or `a.equals(b)`.
    fn compared(&self, node: Node<'t>, methods: &[&str]) -> Option<(Node<'t>, Node<'t>)> {
        let context = self.body.context;
        if called(context, node).is_some_and(|name| methods.contains(&name)) {
            let [only] = arguments(node)[..] else { return None };
            return Some((node.child_by_field_name("object")?, only));
        }
        let operator = node
            .child_by_field_name("operator")
            .map(|operator| context.text(operator));
        (node.kind() == "binary_expression" && matches!(operator, Some("==" | "!=")))
            .then(|| node.child_by_field_name("left").zip(node.child_by_field_name("right")))
            .flatten()
    }

    fn either(&self, methods: &[&str], test: impl Fn(Node<'t>, Node<'t>) -> bool) -> bool {
        self.any(|node| {
            self.compared(node, methods)
                .is_some_and(|(one, two)| test(one, two) || test(two, one))
        })
    }

    /// `getClass()` of this object compared with anything.
    fn own_class(&self) -> bool {
        let context = self.body.context;
        self.either(&["equals", "isInstance"], |one, _| {
            bare(context, self.value(one), "getClass").is_some_and(on_this)
        })
    }

    /// The argument's class compared with the literal of the own class.
    fn constant_class(&self) -> Option<Node<'t>> {
        let context = self.body.context;
        let tests = |one: Node<'t>, two: Node<'t>| {
            let literal = self.value(two);
            literal.kind() == "class_literal"
                && self.own_type(literal.named_child(0))
                && bare(context, self.value(one), "getClass")
                    .flatten()
                    .is_some_and(|object| self.argument(object))
        };
        self.find(|node| {
            self.compared(node, &["equals"])
                .is_some_and(|(one, two)| tests(one, two) || tests(two, one))
        })
    }

    fn find(&self, test: impl Fn(Node<'t>) -> bool) -> Option<Node<'t>> {
        self.body.nodes.iter().copied().find(|node| test(*node))
    }

    /// `x.getClass().getName().equals(y.getClass().getName())`, one of them a class literal perhaps.
    fn class_names(&self) -> Option<Node<'t>> {
        let context = self.body.context;
        let named = |node: Node<'t>| {
            let class = bare(context, node, "getName").flatten()?;
            let found = bare(context, class, "getClass").is_some();
            (found || class.kind() == "class_literal").then_some(found)
        };
        self.find(|node| {
            called(context, node) == Some("equals")
                && self
                    .compared(node, &["equals"])
                    .and_then(|(one, two)| named(one).zip(named(two)))
                    .is_some_and(|(one, two)| one || two)
        })
    }

    /// Whether the code tests the class through `Class.isInstance`, called or as a method reference.
    fn asks_class(&self) -> bool {
        let context = self.body.context;
        self.any(|node| match node.kind() {
            "method_invocation" => {
                called(context, node) == Some("isInstance")
                    && context
                        .resolver
                        .resolve_call(node)
                        .is_some_and(|call| call.declaring == "java.lang.Class")
            }
            "method_reference" => context.text(node).ends_with(".class::isInstance"),
            _ => false,
        })
    }

    /// Whether the argument goes to a method of the project, or to one that is not known, which may do the test.
    fn hands_on(&self) -> bool {
        let context = self.body.context;
        self.any(|node| {
            called(context, node).is_some()
                && arguments(node).into_iter().any(|argument| self.argument(argument))
                && context.resolver.resolve_call(node).is_none_or(|call| {
                    context.classes.contains_key(&call.declaring)
                        || context.project.sources.contains_key(&call.declaring)
                })
        })
    }
}

fn takes_object(context: &Context, class: Node, member: Node) -> bool {
    let named = member
        .child_by_field_name("name")
        .is_some_and(|name| context.text(name) == "equals");
    class.kind() == "class_declaration"
        && !has_modifier(class, "abstract")
        && member.kind() == "method_declaration"
        && named
        && takes(
            &context.resolver.parameters(member.child_by_field_name("parameters")).0,
            OBJECT,
        )
}

/// Whether the class declares an `equals(Object)` that tests `instanceof` the class and does not ask `super`.
fn tests_itself(context: &Context, name: &str) -> Option<bool> {
    let class = *context.classes.get(name)?;
    let body = class.child_by_field_name("body")?;
    let equals = named_children(body)
        .into_iter()
        .find(|member| takes_object(context, class, *member))
        .and_then(|member| Equals::new(context, name, member));
    Some(equals.is_some_and(|equals| equals.tests() && !equals.asks_super()))
}

fn above_tests_itself(context: &Context, above: &str) -> bool {
    let binary = names::binary(context, above);
    if include_str!("testing.txt").lines().any(|line| line == binary) {
        return true;
    }
    tests_itself(context, above)
        .or_else(|| {
            context
                .elsewhere
                .within(context.project, above, |other| tests_itself(other, above))
                .flatten()
        })
        .unwrap_or(false)
}

/// The superclass whose `equals` disagrees with this one.
fn disagrees(context: &Context, shape: &Shape, equals: &Equals) -> Option<String> {
    if has_modifier(shape.class, "abstract") || !equals.tests() || equals.asks_super() || equals.own_class() {
        return None;
    }
    if hardened() && !methods(context, shape, "canEqual").is_empty() {
        return None;
    }
    let above = context.resolver.index.get(&shape.own)?.superclass.clone()?;
    (above != OBJECT && above_tests_itself(context, &above)).then_some(above)
}

fn is_final(shape: &Shape) -> bool {
    has_modifier(shape.class, "final") || matches!(shape.class.kind(), "record_declaration" | "enum_declaration")
}

pub fn check(context: &Context, shape: &Shape) {
    let interface = matches!(
        shape.class.kind(),
        "interface_declaration" | "annotation_type_declaration"
    );
    if interface || !context.wants(PATTERNS) {
        return;
    }
    let declared = methods(context, shape, "equals");
    let Some((method, _)) = declared.into_iter().find(|(_, parameters)| takes(parameters, OBJECT)) else {
        return;
    };
    let Some((equals, line)) = Equals::new(context, &shape.own, method).zip(lines::method_start(context, method))
    else {
        return;
    };
    let binary = names::binary(context, &shape.own);
    let label = format!("{binary}.equals(Object)");
    let own = |pattern: &'static str, line: usize, priority: u8, said: &str| {
        if context.wants(&[pattern]) {
            let (message, arguments) = (format!("{label} {said}"), vec![label.clone()]);
            let place = place::function(&label);
            context.report_listed(pattern, method, line, message, place, priority, arguments);
        }
    };
    if let Some(above) = disagrees(context, shape, &equals).filter(|_| context.wants(&[OVERRIDING])) {
        let overridden = format!("{}.equals(Object)", names::binary(context, &above));
        let place = called_place(context, method, &overridden);
        let above = shown(context, &shape.own, &above);
        let message = format!("{binary} overrides equals in {above} and may not be symmetric");
        let arguments = vec![binary, label.clone(), above];
        context.report_listed(OVERRIDING, method, line, message, place, 2, arguments);
    }
    let (constants, alone) = constants(context, equals.code);
    if !constants.is_empty() {
        for (line, value) in constants.into_iter().filter(|_| alone || !hardened()) {
            let pattern = if value { TRUE } else { FALSE };
            own(pattern, line, 1, &format!("always returns {value}"));
        }
        return;
    }
    let (literal, by_name) = (equals.constant_class(), equals.class_names());
    if let Some(at) = literal.filter(|_| !is_final(shape)) {
        own(CONSTANT, after(context, at), 2, "fails for subtypes");
    }
    if let Some(at) = by_name {
        own(
            NAMED,
            called_line(context, at),
            2,
            "compares class names rather than class objects",
        );
    }
    let known = literal.is_some()
        || by_name.is_some()
        || equals.tests_above()
        || equals.own_class()
        || like_object(context, equals.code, &equals.parameter)
        || equals.compares_elsewhere();
    if !known && !(hardened() && (equals.hands_on() || equals.asks_class())) {
        own(UNUSUAL, line, 2, "is unusual");
    }
}
