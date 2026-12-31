//! Calls that ask a collection for something it cannot hold (GC_UNRELATED_TYPES) or hand it itself: a collection that
//! would contain itself (DMI_COLLECTIONS_SHOULD_NOT_CONTAIN_THEMSELVES), `c.removeAll(c)`
//! (DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION), `c.containsAll(c)` and `c.retainAll(c)`
//! (DMI_VACUOUS_SELF_COLLECTION_CALL).
//!
//! Measured on SpotBugs 4.9.8 (labs in `tests/fixtures/spotbugs/unrelated_contains*`): the type arguments of the
//! collection are read by position, so a class of the project counts when it hands on its own ones, at priority 2; an
//! `EnumMap` does not count, nor does a call an `assertFalse` ends with. SpotBugs fails on a whole class where an array
//! of a primitive meets another array; the engine reports nothing for that call only. It takes a collection of
//! `? super X` for one of `X`, though it may hold anything above: outside `--spotbugs-exact` such a collection does not
//! count, and neither does a call the code expects to be false in another way.
use super::super::values::{Note, Value, Walk};
use super::kinds::{passed, text};
use super::relate::{Verdict, relate};
use super::report::{Found, denied, last_of};
use crate::java::spotbugs::Context;
use crate::java::spotbugs::names;
use crate::java::types::expr::Call;
use crate::java::types::model::Type;
use tree_sitter::Node;

pub const UNRELATED: &str = "GC_UNRELATED_TYPES";
pub const ITSELF: &str = "DMI_COLLECTIONS_SHOULD_NOT_CONTAIN_THEMSELVES";
pub const CLEARS: &str = "DMI_USING_REMOVEALL_TO_CLEAR_COLLECTION";
pub const VACUOUS: &str = "DMI_VACUOUS_SELF_COLLECTION_CALL";
pub const PATTERNS: &[&str] = &[UNRELATED, ITSELF, CLEARS, VACUOUS];

const COLLECTION: &str = "java.util.Collection";
const MAP: &str = "java.util.Map";
const SHARED_MAPS: &[&str] = &[
    "java.util.concurrent.ConcurrentMap",
    "java.util.concurrent.ConcurrentHashMap",
];

/// What an argument is compared with.
#[derive(Clone, Copy, PartialEq)]
enum Against {
    /// The type argument at that place.
    Held(usize),
    /// What the collection holds, with what the collection handed over holds.
    All,
}

/// The names of the calls below, to tell a candidate without resolving it.
pub const CALLS: &[&str] = &[
    "contains",
    "containsAll",
    "containsKey",
    "containsValue",
    "get",
    "indexOf",
    "lastIndexOf",
    "remove",
    "removeAll",
    "removeFirstOccurrence",
    "removeLastOccurrence",
    "retainAll",
];

/// Whether a call is on a collection or map, or on no object.
pub fn on_collection(context: &Context, call: Node) -> bool {
    let index = context.resolver.index;
    call.child_by_field_name("object").is_none_or(|object| {
        let kind = context.resolver.type_of(object).map(|kind| kind.erased().name());
        kind.is_none_or(|kind| [COLLECTION, MAP].iter().any(|above| index.is_subtype(&kind, above)))
    })
}

/// What each argument of a call of a collection or map is compared with; empty for any other call.
fn asked(walk: &Walk, found: &Call) -> Vec<Against> {
    let index = walk.context.resolver.index;
    let under =
        |above: &str| index.is_subtype(&found.declaring, above) || index.is_subtype(&found.receiver.name(), above);
    if found.method.is_static {
        return Vec::new();
    }
    let parameters: Vec<String> = found.method.parameters.iter().map(Type::name).collect();
    let parameters: Vec<&str> = parameters.iter().map(String::as_str).collect();
    let object = "java.lang.Object";
    let name = found.method.name.as_str();
    if under(COLLECTION) {
        return match (name, parameters.as_slice()) {
            ("containsAll" | "removeAll" | "retainAll", [only]) if *only == COLLECTION => vec![Against::All],
            (
                "contains" | "remove" | "indexOf" | "lastIndexOf" | "removeFirstOccurrence" | "removeLastOccurrence",
                [only],
            ) if *only == object => vec![Against::Held(0)],
            ("indexOf" | "lastIndexOf", [first, "int"]) if *first == object => vec![Against::Held(0)],
            _ => Vec::new(),
        };
    }
    let table = index.is_subtype(&found.receiver.name(), "java.util.Hashtable")
        || index.is_subtype(&found.receiver.name(), "java.util.concurrent.ConcurrentHashMap");
    if !under(MAP) {
        return Vec::new();
    }
    match (name, parameters.as_slice()) {
        ("containsKey" | "get" | "remove", [only]) if *only == object => vec![Against::Held(0)],
        ("containsValue", [only]) if *only == object => vec![Against::Held(1)],
        ("contains", [only]) if *only == object && table => vec![Against::Held(1)],
        ("remove", [first, second])
            if *first == object && *second == object && SHARED_MAPS.contains(&found.declaring.as_str()) =>
        {
            vec![Against::Held(0), Against::Held(1)]
        }
        _ => Vec::new(),
    }
}

/// The type a collection expects, from its type argument: that of `? extends X` and `? super X` is `X`.
fn expected(argument: &Type) -> Option<Type> {
    match argument {
        Type::Bounded(above, bound) => (!above || !crate::java::spotbugs::hardened()).then(|| (**bound).clone()),
        Type::Wildcard | Type::Variable(_) => None,
        other => Some(other.clone()),
    }
}

/// How sure SpotBugs is that a collection never holds a value of a type.
fn apart(walk: &Walk, held: &Type, asked: &Type) -> Option<u8> {
    let arrays = matches!((held, asked), (Type::Array(_), Type::Array(_)));
    let open = matches!(held, Type::Variable(_)) || matches!(asked, Type::Variable(_));
    if open || arrays && (primitive_array(held) || primitive_array(asked)) {
        return None;
    }
    let Verdict { pattern, priority, .. } = relate(walk.context, held, asked, true)?;
    match pattern {
        super::relate::SAME_ARRAYS => None,
        super::relate::ARRAYS => Some(1),
        super::relate::INTERFACES => Some(2),
        _ => Some(priority),
    }
}

fn primitive_array(kind: &Type) -> bool {
    matches!(kind, Type::Array(element) if matches!(**element, Type::Primitive(_)))
}

impl<'a> Walk<'_, 'a> {
    /// A call of a collection or map: whether what it is handed can be in it.
    pub fn asks(&mut self, node: Node<'a>, found: &Call, held: Option<&Value>, values: &[Value]) {
        let asked = asked(self, found);
        let arguments = passed(node);
        if asked.is_empty() || arguments.len() != values.len() || arguments.len() < asked.len() {
            return;
        }
        let object = node.child_by_field_name("object");
        let receiver = match (held, object) {
            (Some(held), _) => held.clone(),
            (None, Some(object)) if object.kind() == "super" => return,
            _ => (0, None),
        };
        let own = self.own(node);
        self.itself(node, found, &receiver, &values[0], &own);
        let (Some(object), Some(_)) = (object, held) else {
            return;
        };
        if last_of(self.context, node, "assertFalse") || crate::java::spotbugs::hardened() && denied(self.context, node)
        {
            return;
        }
        let Some(Type::Class(name, holds)) = self.given(object, receiver.1.as_ref()) else {
            return;
        };
        let binary = names::binary(self.context, &name);
        if name == "java.util.EnumMap" {
            return;
        }
        if !self.hands_on(&name, holds.len()) {
            return;
        }
        let ours = names::package_of(&own).to_string();
        for (against, (argument, value)) in asked.into_iter().zip(arguments.iter().zip(values)) {
            let Some(given) = self.boxed_given(*argument, value) else {
                continue;
            };
            let mut asked = given.clone();
            let (priority, wanted) = match against {
                Against::Held(at) => {
                    let Some(wanted) = expected(&holds[at]) else { continue };
                    let bare = matches!(&wanted, Type::Class(object, _) if object == "java.lang.Object");
                    if bare {
                        continue;
                    }
                    let named = if matches!(holds[at], Type::Bounded(true, _)) {
                        Type::class("java.lang.Object")
                    } else {
                        wanted.clone()
                    };
                    (apart(self, &wanted, &given), named)
                }
                Against::All => {
                    let (Type::Class(_, theirs), Some(wanted)) = (&given, expected(&holds[0])) else {
                        continue;
                    };
                    let [only] = theirs.as_slice() else { continue };
                    let object = |kind: &Type| matches!(kind, Type::Class(name, _) if name == "java.lang.Object");
                    if only.is_wildcard() || object(&wanted) {
                        continue;
                    }
                    asked = only.clone();
                    (apart(self, &wanted, only), Type::Class(name.clone(), holds.clone()))
                }
            };
            let Some(priority) = priority else { continue };
            let priority = if binary.starts_with("java.util.") { priority } else { 2 };
            let shown = [text(self, &given, Some(&ours)), text(self, &wanted, Some(&ours))];
            let mut notes = self.notes_of(&[receiver.0]);
            if !matches!(value.1, Some(Type::Primitive(_))) {
                notes.append(&mut self.notes_of(&[value.0]));
            }
            notes.push(Note::Method(self.equals_of(&asked)));
            self.calls.push(Found {
                node,
                notes,
                pattern: UNRELATED,
                priority,
                message: format!(
                    "{} is incompatible with expected argument type {} in ",
                    shown[0], shown[1]
                ),
                in_method: true,
                arguments: shown.to_vec(),
                key: self.key(argument, &found.method.name),
                tested: None,
            });
        }
    }

    /// Whether a class has the type parameters of `Collection` or `Map` and hands them on in that order.
    fn hands_on(&self, name: &str, count: usize) -> bool {
        let index = self.context.resolver.index;
        let (above, wanted) = if index.is_subtype(name, MAP) {
            (MAP, 2)
        } else {
            (COLLECTION, 1)
        };
        let own: Vec<Type> = (0..count).map(|at| Type::Variable(format!("#{at}"))).collect();
        count == wanted && index.arguments_as(&Type::Class(name.to_string(), own.clone()), above) == Some(own)
    }

    /// A collection handed to itself.
    fn itself(&mut self, node: Node<'a>, found: &Call, receiver: &Value, argument: &Value, own: &str) {
        let null = self.origins[argument.0 as usize] == super::super::values::Origin::Null;
        let outer = receiver.0 == 0 && node.child_by_field_name("object").is_none() && !self.inherits(node, found);
        if receiver.0 != argument.0 || null || outer {
            return;
        }
        let name = found.method.name.as_str();
        let holder = match &receiver.1 {
            Some(kind) if receiver.0 != 0 => {
                let written = node
                    .child_by_field_name("object")
                    .and_then(|object| self.kind_of(object));
                written.unwrap_or_else(|| kind.clone()).erased().name()
            }
            _ => self.around(node),
        };
        let parameters: Vec<String> = found
            .method
            .parameters
            .iter()
            .map(|kind| names::simple(self.context, kind))
            .collect();
        let binary = names::binary(self.context, &holder);
        let signature = format!("{name}({})", parameters.join(", "));
        let mut notes = self.notes_of(&[receiver.0]);
        notes.push(Note::Method(format!("{binary}.{signature}")));
        let (pattern, priority, message, in_method, arguments) = match name {
            "removeAll" => (
                CLEARS,
                2,
                "removeAll used to clear a collection in ".to_string(),
                true,
                Vec::new(),
            ),
            "containsAll" | "retainAll" => (
                VACUOUS,
                2,
                format!("For any collection c, calling c.{name}(c) doesn't make sense"),
                false,
                vec![name.to_string()],
            ),
            _ => {
                let near = names::package_of(&binary) == names::package_of(own) && !names::package_of(own).is_empty();
                let called = if binary == own {
                    signature.clone()
                } else if near {
                    format!("{}.{signature}", names::short(&binary))
                } else {
                    format!("{binary}.{signature}")
                };
                let message = format!("Collections should not contain themselves in call to {called}");
                (ITSELF, 1, message, false, vec![called])
            }
        };
        self.calls.push(Found {
            node,
            notes,
            pattern,
            priority,
            message,
            in_method,
            arguments,
            key: signature,
            tested: None,
        });
    }
}
