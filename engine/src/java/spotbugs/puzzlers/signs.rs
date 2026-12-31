//! Whether a number can be negative: as SpotBugs knows it (`known`), and as the code shows it (`never_negative`).
use super::super::dumb::numbers::values::{
    binary_operator, held, local, nonnegative, operands, primitive, stores, whole,
};
use super::Method;
use crate::engine::source::ancestor;
use crate::java::helpers::arguments;
use crate::java::types::expr::unwrap;
use crate::java::types::model::Type;
use std::cell::{Cell, RefCell};
use tree_sitter::Node;

const STEPS: usize = 200;
/// Methods without arguments whose answer counts something, wherever they are declared.
const COUNTS: &[&str] = &["length", "size", "ordinal", "cardinality"];
/// Static methods of the JDK that never answer a negative number, whatever they are given.
const NEVER: &[(&str, &str)] = &[
    ("java.lang.Integer", "bitCount"),
    ("java.lang.Integer", "numberOfLeadingZeros"),
    ("java.lang.Integer", "numberOfTrailingZeros"),
    ("java.lang.Long", "bitCount"),
    ("java.lang.Long", "numberOfLeadingZeros"),
    ("java.lang.Long", "numberOfTrailingZeros"),
];

/// Types whose `nextInt(bound)` answers less than the bound and never less than 0; the argument of a `Scanner` is a
/// radix.
const BOUNDED: &[&str] = &[
    "java.util.Random",
    "java.util.SplittableRandom",
    "java.util.random.RandomGenerator",
    "java.util.concurrent.ThreadLocalRandom",
];

fn absolute(method: &Method, node: Node) -> bool {
    node.kind() == "method_invocation"
        && method
            .context
            .resolver
            .resolve_call(node)
            .is_some_and(|call| call.method.name == "abs" && call.declaring.starts_with("java.lang."))
}

/// The variable of a loop over `char` values.
fn character(method: &Method, node: Node) -> bool {
    let (context, name) = (method.context, method.context.text(node));
    let named = |part: Node| {
        part.child_by_field_name("name")
            .is_some_and(|part| context.text(part) == name)
    };
    let mut outer = ancestor(node, &["enhanced_for_statement"]);
    while let Some(around) = outer.filter(|around| !named(*around)) {
        outer = ancestor(around, &["enhanced_for_statement"]);
    }
    let values = outer.and_then(|around| around.child_by_field_name("value"));
    let kind = values.and_then(|values| context.resolver.type_of(values));
    stores(context, node, name).is_empty()
        && matches!(kind, Some(Type::Array(element)) if matches!(*element, Type::Primitive("char")))
}

/// A `char`, a length, a masked `int`, the size of a `Collection` or `Math.abs`, also through a local.
pub fn known(method: &Method, node: Node, depth: usize) -> bool {
    let (context, node) = (method.context, unwrap(node));
    nonnegative(context, node, depth)
        || absolute(method, node)
        || (local(context, node)
            && (character(method, node) || held(context, node, depth, &|value, depth| known(method, value, depth))))
}

/// One question about a value: the locals whose writes are being read, which are taken to hold what is to be shown,
/// and how many values it may still look at.
struct Question<'m, 'c, 'a> {
    method: &'m Method<'c, 'a>,
    open: RefCell<Vec<String>>,
    left: Cell<usize>,
}

pub fn never_negative(method: &Method, node: Node) -> bool {
    let question = Question {
        method,
        open: RefCell::default(),
        left: Cell::new(STEPS),
    };
    question.holds(node)
}

impl Question<'_, '_, '_> {
    fn counts(&self, node: Node) -> bool {
        let context = self.method.context;
        let Some(call) = context.resolver.resolve_call(node) else {
            return false;
        };
        let given = arguments(node);
        let name = call.method.name.as_str();
        match given.len() {
            0 => COUNTS.contains(&name),
            1 if name == "nextInt" => BOUNDED.contains(&call.declaring.as_str()),
            1 => NEVER.contains(&(call.declaring.as_str(), name)),
            2 if call.declaring == "java.lang.Math" => match name {
                "max" => given.iter().any(|value| self.holds(*value)),
                "min" => given.iter().all(|value| self.holds(*value)),
                "floorMod" => whole(context, given[1]).is_some_and(|by| by > 0),
                _ => false,
            },
            _ => false,
        }
    }

    /// Whether every write to a local keeps it from being negative, as for a counter that starts at 0 and only goes
    /// up. An overflow is not looked at.
    fn counted(&self, node: Node) -> bool {
        let context = self.method.context;
        let name = context.text(node);
        if !local(context, node) {
            return false;
        }
        if self.open.borrow().iter().any(|open| open == name) {
            return true;
        }
        self.open.borrow_mut().push(name.to_string());
        let kept = held(context, node, 0, &|store, _| match store.kind() {
            "update_expression" => context.text(store).contains("++"),
            _ => self.holds(store),
        });
        self.open.borrow_mut().pop();
        kept
    }

    fn holds(&self, node: Node) -> bool {
        let (context, node) = (self.method.context, unwrap(node));
        let left = self.left.get();
        if left == 0 {
            return false;
        }
        self.left.set(left - 1);
        if let Some(value) = whole(context, node) {
            return value >= 0;
        }
        if known(self.method, node, 0) || self.method.narrowed.contains(&node.id()) {
            return true;
        }
        match node.kind() {
            "method_invocation" => self.counts(node),
            "binary_expression" | "assignment_expression" => self.computed(node),
            "ternary_expression" => ["consequence", "alternative"]
                .iter()
                .all(|side| node.child_by_field_name(side).is_some_and(|side| self.holds(side))),
            "cast_expression" => node.child_by_field_name("value").is_some_and(|value| {
                matches!(context.resolver.type_of(node), Some(Type::Primitive("int")))
                    && matches!(primitive(context, value), Some("int" | "char" | "short" | "byte"))
                    && self.holds(value)
            }),
            "identifier" => self.counted(node),
            _ => false,
        }
    }

    fn computed(&self, node: Node) -> bool {
        let context = self.method.context;
        let Some((left, right)) = operands(node) else {
            return false;
        };
        match binary_operator(context, node) {
            "" => self.holds(right),
            "+" | "*" | "/" | "|" | "^" => self.holds(left) && self.holds(right),
            "%" | ">>" => self.holds(left),
            ">>>" => {
                let cleared = whole(context, right).is_some_and(|by| by & 31 != 0);
                (cleared && primitive(context, node) == Some("int")) || self.holds(left)
            }
            "&" => self.holds(left) || self.holds(right),
            _ => false,
        }
    }
}
