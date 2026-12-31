//! Which pattern `equals` between values of two types is, from the types alone. Measured on SpotBugs 4.9.8 (labs in
//! `tests/fixtures/spotbugs/unrelated_equals*`).
use super::super::pairs::{ARRAY_SUPERS, BOXES, known};
use crate::java::spotbugs::Context;
use crate::java::types::model::{ClassInfo, Type, flag};

pub const TYPES: &str = "EC_UNRELATED_TYPES";
pub const CLASS_AND_INTERFACE: &str = "EC_UNRELATED_CLASS_AND_INTERFACE";
pub const INTERFACES: &str = "EC_UNRELATED_INTERFACES";
pub const ARRAY_AND_OTHER: &str = "EC_ARRAY_AND_NONARRAY";
pub const SAME_ARRAYS: &str = "EC_BAD_ARRAY_COMPARE";
pub const ARRAYS: &str = "EC_INCOMPATIBLE_ARRAY_COMPARE";

const COLLECTIONS: &[&str] = &["java.util.List", "java.util.Set", "java.util.Map"];

/// JDK interfaces SpotBugs has seen a class of when it judges two interfaces.
const IMPLEMENTED: &[&str] = &[
    "java.io.Closeable",
    "java.io.Flushable",
    "java.io.Serializable",
    "java.lang.Appendable",
    "java.lang.AutoCloseable",
    "java.lang.CharSequence",
    "java.lang.Cloneable",
    "java.lang.Comparable",
    "java.lang.Iterable",
    "java.lang.Readable",
    "java.lang.Runnable",
    "java.lang.reflect.Member",
    "java.lang.reflect.Type",
    "java.util.Collection",
    "java.util.Comparator",
    "java.util.Deque",
    "java.util.Iterator",
    "java.util.List",
    "java.util.Map",
    "java.util.Map.Entry",
    "java.util.Queue",
    "java.util.RandomAccess",
    "java.util.Set",
    "java.util.SortedMap",
    "java.util.concurrent.Executor",
    "java.util.concurrent.ExecutorService",
    "java.util.function.Consumer",
];

/// The exported supertypes of each JDK class that joins types otherwise unrelated, such as `List` and `Deque` in
/// `LinkedList`. Read with reflection from JDK 21, without `java.desktop`; a class with no more of them than another is
/// left out. SpotBugs knows only the classes it happened to read, so it takes some of these types for unrelated.
const SHARED: &str = include_str!("shared.txt");

/// Whether a class of the sources or of the JDK is of both types.
fn joined(context: &Context, one: &str, two: &str) -> bool {
    let both = |line: &str| {
        let mut names = [false; 2];
        for name in line.split(' ') {
            names[0] |= name == one;
            names[1] |= name == two;
        }
        names == [true; 2]
    };
    common_box(context, one, two) || SHARED.lines().any(both) || context.resolver.index.common_below(one, two)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Verdict {
    pub pattern: &'static str,
    pub priority: u8,
    /// Two classes: SpotBugs is less sure when the `equals` of the left one tests for the right one.
    pub classes: bool,
    /// Whether it names the `equals` that is called.
    pub named: bool,
}

fn verdict(pattern: &'static str, priority: u8) -> Option<Verdict> {
    Some(Verdict {
        pattern,
        priority,
        classes: false,
        named: true,
    })
}

/// `equals` called on a value of the type `left` with one of the type `right`; `None` when they may be equal. `deep`
/// also compares the type arguments of types that are no collections, as for what a collection holds.
pub fn relate(context: &Context, left: &Type, right: &Type, deep: bool) -> Option<Verdict> {
    match (left, right) {
        (Type::Array(one), Type::Array(two)) => {
            let pattern = if elements(context, one, two) {
                SAME_ARRAYS
            } else {
                ARRAYS
            };
            verdict(pattern, 2).map(|found| Verdict { named: false, ..found })
        }
        (Type::Array(_), Type::Variable(_)) => {
            verdict(ARRAY_AND_OTHER, 1).map(|found| Verdict { named: false, ..found })
        }
        (Type::Array(_), Type::Class(name, _)) | (Type::Class(name, _), Type::Array(_)) => {
            let apart = known(context, name) && !ARRAY_SUPERS.contains(&name.as_str());
            let found = verdict(ARRAY_AND_OTHER, 1).filter(|_| apart)?;
            Some(Verdict { named: false, ..found })
        }
        (Type::Class(one, first), Type::Class(two, second)) => {
            if !known(context, one) || !known(context, two) {
                return None;
            }
            let index = context.resolver.index;
            if index.is_subtype_seen(one, two) || index.is_subtype_seen(two, one) {
                return arguments(context, (one, first), (two, second), deep);
            }
            classes(context, one, two)
        }
        _ => None,
    }
}

/// Whether two arrays may hold the same elements.
fn elements(context: &Context, one: &Type, two: &Type) -> bool {
    let (one, two) = (one.erased(), two.erased());
    match (&one, &two) {
        (Type::Primitive(first), Type::Primitive(second)) => first == second,
        (Type::Primitive(_), _) | (_, Type::Primitive(_)) => false,
        _ => super::super::pairs::related(context, &one, &two),
    }
}

/// The first type arguments that cannot be equal, of two related collections or maps with as many of them.
fn arguments(
    context: &Context,
    (one, first): (&String, &[Type]),
    (two, second): (&String, &[Type]),
    deep: bool,
) -> Option<Verdict> {
    let index = context.resolver.index;
    let holder = |name: &str| {
        ["java.util.Map", "java.util.Collection"]
            .iter()
            .any(|above| index.is_subtype(name, above))
    };
    if first.len() != second.len() || !(deep || holder(one) && holder(two)) {
        return None;
    }
    first.iter().zip(second).find_map(|(one, two)| {
        let one = match one {
            Type::Bounded(false, bound) if deep => bound,
            other => other,
        };
        let found = relate(context, one, two, deep)?;
        match found.pattern {
            SAME_ARRAYS => None,
            ARRAYS => verdict(TYPES, 1),
            _ => Some(Verdict {
                classes: false,
                ..found
            }),
        }
    })
}

fn classes(context: &Context, one: &str, two: &str) -> Option<Verdict> {
    let index = context.resolver.index;
    let (first, second) = (index.get(one)?, index.get(two)?);
    let closed = |info: &ClassInfo| info.flags & (flag::FINAL | flag::ENUM | flag::RECORD) != 0;
    let util = |name: &str| name.starts_with("java.util.");
    let shares = |shared: &&str| index.is_subtype_seen(one, shared) && index.is_subtype_seen(two, shared);
    match (first.is_interface, second.is_interface) {
        (false, false) => {
            let found = verdict(TYPES, 1).filter(|_| !COLLECTIONS.iter().any(|shared| shares(&shared)))?;
            Some(Verdict { classes: true, ..found })
        }
        (true, true) => {
            if joined(context, one, two) {
                return None;
            }
            let seen = |name: &str| IMPLEMENTED.contains(&name) || index.common_below(name, name);
            verdict(INTERFACES, 2).filter(|_| seen(one) && seen(two))
        }
        (above, _) => {
            if joined(context, one, two) {
                return None;
            }
            if closed(if above { second } else { first }) {
                verdict(CLASS_AND_INTERFACE, 1)
            } else if util(one) || util(two) {
                verdict(TYPES, 1).map(|found| Verdict { named: false, ..found })
            } else {
                verdict(CLASS_AND_INTERFACE, 2)
            }
        }
    }
}

/// Whether a string or a boxed value is of both types.
fn common_box(context: &Context, one: &str, two: &str) -> bool {
    let index = context.resolver.index;
    BOXES
        .iter()
        .chain(&["java.lang.String"])
        .any(|class| index.is_subtype(class, one) && index.is_subtype(class, two))
}
