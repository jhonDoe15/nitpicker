//! `equals` between values of types that are never equal: EC_UNRELATED_TYPES, EC_UNRELATED_CLASS_AND_INTERFACE,
//! EC_UNRELATED_INTERFACES, EC_ARRAY_AND_NONARRAY, EC_BAD_ARRAY_COMPARE and EC_INCOMPATIBLE_ARRAY_COMPARE. It counts
//! for `a.equals(b)`, `Objects.equals(a, b)`, Guava's `Objects.equal(a, b)` and any static `void assertEquals(Object,
//! Object)`, not where the call is the last argument of an `assertFalse`. One of two classes is less sure, and hidden,
//! when the `equals` it calls tests its argument for exactly the other class; that `equals` may be in another file, so
//! those findings wait for the whole run.
//!
//! Outside `--spotbugs-exact` an `equals` the code expects to be false in another way is left alone too.
use super::super::others::labels;
use super::super::values::{Note, Value, Walk, box_of};
use super::super::{lines, place_of, reach};
use super::collections;
use super::kinds::{passed, text};
use super::relate::{self, relate};
use crate::engine::finding::Finding;
use crate::engine::source::parent;
use crate::java::spotbugs::{Context, names};
use crate::java::types::expr::Call;
use crate::java::types::model::{OBJECT, Type};
use crate::java::types::scope::enclosing_types;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use tree_sitter::Node;

pub const PATTERNS: &[&str] = &[
    relate::TYPES,
    relate::CLASS_AND_INTERFACE,
    relate::INTERFACES,
    relate::ARRAY_AND_OTHER,
    relate::SAME_ARRAYS,
    relate::ARRAYS,
];

/// A call to report.
#[derive(Clone)]
pub struct Found<'a> {
    pub node: Node<'a>,
    pub notes: Vec<Note>,
    pub pattern: &'static str,
    pub priority: u8,
    /// The message, up to the method around when `in_method` says that it ends with it.
    pub message: String,
    pub in_method: bool,
    pub arguments: Vec<String>,
    /// What tells two calls with the same message and notes apart.
    pub key: String,
    /// The class whose `equals` runs, and the class it must not test its argument for.
    pub tested: Option<(String, String)>,
}

/// The types the `equals(Object)` of each class of the run tests its argument for, and the findings that wait for them.
#[derive(Default)]
pub struct Equalities {
    tests: Mutex<HashMap<String, HashSet<String>>>,
    waiting: Mutex<Vec<(String, String, Finding)>>,
}

impl Equalities {
    pub fn note(&self, tests: HashMap<String, HashSet<String>>, waiting: Vec<(String, String, Finding)>) {
        self.tests.lock().unwrap_or_else(PoisonError::into_inner).extend(tests);
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(waiting);
    }

    pub fn settle(&self, out: &mut Vec<Finding>) {
        let tests = self.tests.lock().unwrap_or_else(PoisonError::into_inner);
        let waiting = std::mem::take(&mut *self.waiting.lock().unwrap_or_else(PoisonError::into_inner));
        let tested = |class: &str, other: &str| {
            tests
                .get(class)
                .is_some_and(|tests: &HashSet<String>| tests.contains(other))
        };
        out.extend(
            waiting
                .into_iter()
                .filter(|(class, other, _)| !tested(class, other))
                .map(|(_, _, finding)| finding),
        );
    }
}

/// Whether a call may be one of these, from its name and what it is called on.
pub fn may_ask(context: &Context, call: Node) -> bool {
    let name = call
        .child_by_field_name("name")
        .map_or_default(|name| context.text(name));
    match name {
        "equals" | "equal" | "assertEquals" => context.wants(PATTERNS),
        _ => {
            collections::CALLS.contains(&name)
                && context.wants(collections::PATTERNS)
                && !passed(call).is_empty()
                && collections::on_collection(context, call)
        }
    }
}

/// Whether the declared types alone say that a call compares two values of one class without subclasses.
pub fn surely_same(context: &Context, call: Node) -> bool {
    let name = call
        .child_by_field_name("name")
        .map_or_default(|name| context.text(name));
    let arguments = passed(call);
    let sides = match (name, arguments.as_slice(), call.child_by_field_name("object")) {
        ("equals", [only], Some(object)) => (object, *only),
        ("equals" | "equal" | "assertEquals", [first, second], _) => (*first, *second),
        _ => return false,
    };
    let (Some(Type::Class(one, _)), Some(Type::Class(two, _))) =
        (context.resolver.type_of(sides.0), context.resolver.type_of(sides.1))
    else {
        return false;
    };
    use crate::java::types::model::flag::{ENUM, FINAL, RECORD};
    one == two
        && context
            .resolver
            .index
            .get(&one)
            .is_some_and(|info| info.flags & (FINAL | ENUM | RECORD) != 0 && info.type_parameters.is_empty())
}

impl<'a> Walk<'_, 'a> {
    /// Keeps a call that these patterns report.
    pub fn judge(&mut self, node: Node<'a>, found: &Call, held: Option<&Value>, values: &[Value]) {
        if matches!(found.method.name.as_str(), "equals" | "equal" | "assertEquals") {
            self.equates(node, found, held, values);
        } else {
            self.asks(node, found, held, values);
        }
    }

    fn equates(&mut self, node: Node<'a>, found: &Call, held: Option<&Value>, values: &[Value]) {
        let object = |kind: &Type| matches!(kind, Type::Class(name, _) if name == OBJECT);
        let arguments = passed(node);
        if !found.method.parameters.iter().all(object) || arguments.len() != values.len() {
            return;
        }
        let name = found.method.name.as_str();
        let sides = match (name, found.method.is_static, values) {
            ("equals", false, [argument]) => {
                let receiver = match (node.child_by_field_name("object"), held) {
                    (Some(object), Some(held)) => {
                        let kind = self.receiver_kind(object, held.1.clone());
                        (held.0, self.boxed_given(object, &(held.0, kind)))
                    }
                    _ if !self.inherits(node, found) => return,
                    _ => (0, Some(Type::class(&self.around(node)))),
                };
                [receiver, (argument.0, self.boxed_given(arguments[0], argument))]
            }
            ("equals" | "equal" | "assertEquals", true, [first, second]) => {
                let known = match name {
                    "equals" => found.declaring == "java.util.Objects",
                    "equal" => found.declaring == "com.google.common.base.Objects",
                    _ => found.method.returns.name() == "void",
                };
                if !known {
                    return;
                }
                [
                    (first.0, self.boxed_given(arguments[0], first)),
                    (second.0, self.boxed_given(arguments[1], second)),
                ]
            }
            _ => return,
        };
        let [(left_value, Some(left)), (right_value, Some(right))] = sides else {
            return;
        };
        let Some(verdict) = relate(self.context, &left, &right, false) else {
            return;
        };
        if verdict.classes && self.shared_equals(&left, &right) {
            return;
        }
        let index = self.context.resolver.index;
        let own = self.own(node);
        let test = index.is_subtype(&self.around(node), "junit.framework.TestCase");
        let priority = verdict.priority + u8::from(test);
        if priority > 2 || last_of(self.context, node, "assertFalse") {
            return;
        }
        if crate::java::spotbugs::hardened() && denied(self.context, node) {
            return;
        }
        let shown = [text(self, &left, None), text(self, &right, None)];
        let (message, shown) = match verdict.pattern {
            relate::ARRAY_AND_OTHER => (format!("Calling {}.equals({}) in ", shown[0], shown[1]), shown.to_vec()),
            relate::SAME_ARRAYS => (
                format!("Using .equals to compare two {}'s, (equivalent to ==) in ", shown[1]),
                vec![shown[1].clone()],
            ),
            relate::ARRAYS => (
                format!("Using equals to compare a {} and a {} in ", shown[1], shown[0]),
                vec![shown[1].clone(), shown[0].clone()],
            ),
            _ => (format!("Call to {}.equals({}) in ", shown[0], shown[1]), shown.to_vec()),
        };
        let mut notes = self.notes_of(&[right_value, left_value]);
        if found.method.is_static {
            notes.extend(super::super::called(self.context, node, found).map(Note::Method));
        } else if verdict.named {
            notes.push(Note::Method(self.equals_of(&left)));
        }
        let tested = match (verdict.classes, &left, &right) {
            (true, Type::Class(one, _), Type::Class(two, _)) => {
                self.equals_holder(one).map(|holder| (holder, two.clone()))
            }
            _ => None,
        };
        let last = *arguments.last().unwrap_or(&node);
        let key = self.key(&last, &own);
        self.calls.push(Found {
            node,
            notes,
            pattern: verdict.pattern,
            priority,
            message,
            in_method: true,
            arguments: shown,
            key,
            tested,
        });
    }

    /// The class whose code holds a node.
    pub fn around(&self, node: Node) -> String {
        enclosing_types(self.context.resolver.scope, node)
            .into_iter()
            .next()
            .unwrap_or_default()
    }

    pub fn own(&self, node: Node) -> String {
        names::binary(self.context, &self.around(node))
    }

    /// Whether a call without an object runs on `this` and not on an outer instance.
    pub fn inherits(&self, node: Node, found: &Call) -> bool {
        self.context
            .resolver
            .index
            .is_subtype(&self.around(node), &found.declaring)
    }

    /// The type of a value as `given`, a primitive one boxed. None for one that is a string on some ways only.
    pub fn boxed_given(&self, node: Node<'a>, value: &Value) -> Option<Type> {
        if self.mixed.contains(&value.0) {
            return None;
        }
        let written = self.kind_of(node).filter(|kind| matches!(kind, Type::Primitive(_)));
        match written.as_ref().or(value.1.as_ref()) {
            Some(Type::Primitive("boolean")) => Some(Type::class("java.lang.Boolean")),
            Some(Type::Primitive(name)) => box_of(name).map(Type::class),
            Some(Type::Null) => None,
            Some(Type::Class(name, _)) if name == OBJECT && self.kinds.contains_key(&value.0) => {
                Some(Type::class(super::super::values::STRING))
            }
            kind => self.given(node, kind),
        }
    }

    /// What SpotBugs notes for the values, in that order: `this` is the first local.
    pub fn notes_of(&self, values: &[u32]) -> Vec<Note> {
        values
            .iter()
            .filter_map(|value| {
                if *value == 0 {
                    Some(Note::Local("this".to_string()))
                } else {
                    self.note(*value)
                }
            })
            .collect()
    }

    /// A string literal tells two calls apart, no other argument does.
    pub fn key(&self, argument: &Node, call: &str) -> String {
        if argument.kind() == "string_literal" {
            format!("{call} {}", self.context.text(*argument))
        } else {
            call.to_string()
        }
    }

    /// The class that declares the `equals(Object)` a class has.
    fn equals_holder(&self, class: &str) -> Option<String> {
        let index = self.context.resolver.index;
        std::iter::once(class.to_string())
            .chain(index.superclasses_seen(class))
            .find(|name| index.get_seen(name).is_some_and(declares_equals))
    }

    /// Whether two classes have one `equals` from a class above both, other than that of `Object`, `Enum` or
    /// `Record`.
    fn shared_equals(&self, one: &Type, two: &Type) -> bool {
        let holder = |kind: &Type| {
            self.equals_holder(&kind.name())
                .filter(|name| ![OBJECT, "java.lang.Enum", "java.lang.Record"].contains(&name.as_str()))
        };
        holder(one).is_some_and(|holder_of_one| holder(two) == Some(holder_of_one))
    }

    /// The `equals` a value of a type has, as a note names it. For an interface SpotBugs names that of a class it has
    /// seen, whichever that is: the engine names the one the interface shows.
    pub fn equals_of(&self, kind: &Type) -> String {
        let index = self.context.resolver.index;
        let holder = match kind {
            Type::Class(name, _) => std::iter::once(name.clone())
                .chain(index.lineage_seen(name).iter().skip(1).cloned())
                .find(|name| index.get_seen(name).is_some_and(declares_equals)),
            _ => None,
        };
        let binary = holder.map_or_else(|| OBJECT.to_string(), |name| names::binary(self.context, &name));
        let shown = binary.strip_prefix("java.lang.").unwrap_or(&binary);
        format!("{shown}.equals(Object)")
    }
}

fn declares_equals(info: &crate::java::types::model::ClassInfo) -> bool {
    info.methods.iter().any(|method| {
        method.name == "equals"
            && !method.is_static
            && matches!(method.parameters.as_slice(), [Type::Class(name, _)] if name == OBJECT)
    })
}

/// Whether a node is the last argument of a call of a method with that name.
pub fn last_of(context: &Context, node: Node, name: &str) -> bool {
    asserted_by(context, node)
        .is_some_and(|(call, called)| called == name && passed(call).last().is_some_and(|last| last.id() == node.id()))
}

/// The call a node is an argument of, and its name.
fn asserted_by<'t, 'c>(context: &'c Context, node: Node<'t>) -> Option<(Node<'t>, &'c str)> {
    let call = parent(node)
        .filter(|list| list.kind() == "argument_list")
        .and_then(parent)
        .filter(|call| call.kind() == "method_invocation")?;
    Some((call, context.text(call.child_by_field_name("name")?)))
}

/// Whether a test expects the call to give `false`: under an uneven number of `!` in an `assertTrue` or `assert`, in an
/// `assertFalse` with a message, compared with `false`, or in `assertThat(...).isFalse()`.
pub fn denied(context: &Context, node: Node) -> bool {
    let mut value = node;
    let mut negated = false;
    while let Some(holder) = parent(value) {
        match holder.kind() {
            "parenthesized_expression" => {}
            "unary_expression" => negated = !negated,
            _ => break,
        }
        value = holder;
    }
    if parent(value).is_some_and(|holder| holder.kind() == "assert_statement") {
        return negated;
    }
    let Some((call, name)) = asserted_by(context, value) else {
        return false;
    };
    let compared = |text: &str| {
        passed(call)
            .iter()
            .any(|argument| argument.id() != value.id() && context.text(*argument) == text)
    };
    let chained = || {
        let mut at = call;
        while let Some(next) = parent(at).filter(|next| next.kind() == "method_invocation") {
            let called = next
                .child_by_field_name("name")
                .map_or_default(|name| context.text(name));
            let given = passed(next).first().map(|given| context.text(*given).to_string());
            match (called, given.as_deref()) {
                ("isFalse", _) | ("isEqualTo", Some("false")) | ("isNotEqualTo", Some("true")) => return Some(false),
                ("isTrue", _) | ("isEqualTo", Some("true")) | ("isNotEqualTo", Some("false")) => return Some(true),
                _ => at = next,
            }
        }
        None
    };
    let expected = match name {
        "assertFalse" => Some(false),
        "assertTrue" => Some(true),
        "assertEquals" | "assertThat" if compared("false") || compared("is(false)") => Some(false),
        "assertEquals" | "assertThat" if compared("true") || compared("is(true)") => Some(true),
        "assertThat" => chained(),
        _ => None,
    };
    expected == Some(negated)
}

/// The types every `equals(Object)` of the file tests its argument for.
pub fn tests(context: &Context) -> HashMap<String, HashSet<String>> {
    let mut found: HashMap<String, HashSet<String>> = HashMap::new();
    for (own, class) in &context.classes {
        let kinds = crate::java::spotbugs::equality::tested(context, own, *class);
        if !kinds.is_empty() {
            found.entry(own.clone()).or_default().extend(kinds);
        }
    }
    found
}

/// Reports the calls, or hands back those that wait for the `equals` of another class.
pub fn report(context: &Context, mut found: Vec<Found>) -> Vec<(String, String, Finding)> {
    super::super::visits::sort(context, &mut found, |found| found.node);
    let mut seen = HashSet::new();
    let mut waiting = Vec::new();
    for found in found {
        let Some(class) = enclosing_types(context.resolver.scope, found.node).into_iter().next() else {
            continue;
        };
        let own = names::binary(context, &class);
        let line = lines::line(context, found.node);
        for label in labels(context, found.node, &own) {
            let (message, arguments) = if found.in_method {
                let arguments = found.arguments.iter().chain([&label]).cloned().collect();
                (format!("{}{label}", found.message), arguments)
            } else {
                (found.message.clone(), found.arguments.clone())
            };
            let identity = (
                label.clone(),
                found.pattern,
                found.priority,
                message.clone(),
                found.notes.clone(),
                found.key.clone(),
            );
            if !context.wants(&[found.pattern]) || !seen.insert(identity) {
                continue;
            }
            let place = place_of(&own, &label, &found.notes);
            let listed = context.finding_listed(found.pattern, found.node, line, message, place, arguments);
            let Some(finding) = listed.map(|finding| Finding {
                priority: Some(found.priority),
                ..finding
            }) else {
                continue;
            };
            match &found.tested {
                Some((class, other)) => waiting.push((class.clone(), other.clone(), finding)),
                None => context.push(finding),
            }
        }
    }
    waiting
}

/// Whether a call is in code that runs.
pub fn runs(context: &Context, call: Node) -> bool {
    !reach::dead(context, call) && !reach::unreached(call)
}
