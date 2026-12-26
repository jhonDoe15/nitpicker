//! Decides the field patterns once every file is read. Measured on test code:
//! - PA_PUBLIC_PRIMITIVE_ATTRIBUTE: a public non-final field of a top-level class (not an enum or interface) that
//!   a method of the class itself stores into (a lambda counts; a constructor, the static initializer, a method
//!   named `init` or `initialize` or a nested class does not). Any type. Priority 2. It sits on the first load or
//!   store SpotBugs meets in the whole run, in the file of the class that makes it.
//! - MS_*: a public or protected static field of a class whose compiled form is public (a member class declared
//!   public or protected, or one inside an interface; the fields of an interface count, they are final). Without
//!   a load anywhere in the run the finding is priority 3, which `-medium` hides. "Abroad" means a class of
//!   another package loads or stores the field.
//!   - Final field: an array not known to be empty is MS_MUTABLE_ARRAY abroad (priority 2 for a primitive element
//!     type, else 1), else MS_PKGPROTECT (MS_OOI_PKGPROTECT in an interface). A `Hashtable` is MS_MUTABLE_HASHTABLE
//!     (2) abroad, else MS_MUTABLE_COLLECTION_PKGPROTECT (MS_OOI_PKGPROTECT). A field of a `Collection` or `Map`
//!     type set to a new `ArrayList`, `LinkedList`, `HashMap`, `HashSet`, `TreeMap`, `TreeSet`, `IdentityHashMap`
//!     or `Hashtable` (a subclass counts) or to `Arrays.asList(..)` is MS_MUTABLE_COLLECTION (1) abroad, else
//!     MS_MUTABLE_COLLECTION_PKGPROTECT (MS_OOI_PKGPROTECT). Anything else is quiet.
//!   - Stored outside the static initializer of its class: MS_PKGPROTECT, abroad MS_MUTABLE_ARRAY or
//!     MS_MUTABLE_HASHTABLE (1) for those types, else MS_CANNOT_BE_FINAL (2).
//!   - Otherwise an array not known to be empty or a `Hashtable` is MS_FINAL_PKGPROTECT, abroad MS_MUTABLE_ARRAY
//!     or MS_MUTABLE_HASHTABLE (1); one the static initializer stores more than once is
//!     MS_SHOULD_BE_REFACTORED_TO_BE_FINAL; the rest are MS_SHOULD_BE_FINAL. Both take priority 1 for a
//!     non-array object, else 2.
//!     They sit on the first store of the static initializer, or on no line.
use super::super::order::Visits;
use super::Phase;
use super::{Notes, Write, initializes};
use crate::engine::finding::Finding;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use std::cell::LazyCell;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

type Key = (String, String);

#[derive(Default)]
pub struct Attributes {
    writes: Mutex<HashMap<Key, Vec<Write>>>,
    elements: Mutex<HashMap<Key, Vec<Write>>>,
    quiet: Mutex<HashMap<Key, (String, Vec<&'static str>)>>,
    names: OnceLock<HashSet<String>>,
}

/// The binary name and file of a class of the run.
fn binary(index: &TypeIndex, class: &str) -> String {
    super::super::names::binary_in(index, class)
}

fn nested(info: &ClassInfo) -> bool {
    let simple = if info.package.is_empty() {
        info.name.as_str()
    } else {
        info.name.get(info.package.len() + 1..).unwrap_or_default()
    };
    simple.contains('.')
}

/// Whether the class file of a class is public: a member class declared protected is public there too, and a
/// member of an interface is public.
pub fn compiled_public(index: &TypeIndex, info: &ClassInfo) -> bool {
    if !nested(info) {
        return info.flags & flag::PUBLIC != 0;
    }
    let outer = info.name.rsplit_once('.').and_then(|(outer, _)| index.get(outer));
    info.flags & (flag::PUBLIC | flag::PROTECTED) != 0 || outer.is_some_and(|outer| outer.is_interface)
}

fn field<'i>(index: &'i TypeIndex, key: &Key) -> Option<(&'i ClassInfo, &'i Field)> {
    let info = index.get(&key.0)?;
    Some((info, info.fields.iter().find(|field| field.name == key.1)?))
}

/// One field, with its loads and stores.
struct Judged<'j> {
    info: &'j ClassInfo,
    declared: &'j Field,
    /// The file that declares it.
    declared_in: &'j str,
    stores: &'j [Write],
    /// What SpotBugs prints for it.
    name: String,
}

impl Judged<'_> {
    /// A finding on a load or store, else on no line of the file that declares the field. A load or store in a
    /// file of another package adds that package to the place after a `|`.
    fn finding(&self, (rule, priority): (&str, u8), message: String, at: Option<&Write>) -> Finding {
        let mut place = format!("member:{}", self.name);
        if let Some(write) = at.filter(|write| write.package != self.info.package) {
            place = format!("{place}|{}", write.package);
        }
        Finding {
            file: at.map_or(self.declared_in, |write| write.file.as_str()).to_string(),
            line: at.map_or(0, |write| write.line),
            column: 1,
            rule: rule.to_string(),
            message,
            symbol: Some(place),
            priority: Some(priority),
            arguments: Some(vec![self.name.clone()]),
            end: None,
        }
    }

    fn exposed(&self, elements: &[Write]) -> Option<&'static str> {
        let is = |bit: u32| self.declared.flags & bit != 0;
        let primitive = plain_class(self.info) && is(flag::PUBLIC) && !is(flag::FINAL);
        super::elements::decide(self.info, self.declared, self.stores, elements, primitive)
    }

    fn report_exposed(&self, rule: &str, visits: &Visits) -> Finding {
        let name = &self.name;
        let what = if rule == super::elements::ARRAY {
            format!("Array-type field {name} is public")
        } else {
            format!("Primitive field {name} is public and set from inside the class")
        };
        let message =
            format!("{what}, which makes it too exposed. Consider making it private to limit external accessibility.");
        self.finding((rule, 2), message, first_met(self.stores.iter(), visits))
    }

    fn report_mutable(&self, rule: &str, priority: u8, visits: &Visits) -> Finding {
        let problem = match rule {
            "MS_SHOULD_BE_FINAL" => "isn't final but should be",
            "MS_SHOULD_BE_REFACTORED_TO_BE_FINAL" => "isn't final but should be refactored to be so",
            "MS_FINAL_PKGPROTECT" => "should be both final and package protected",
            "MS_OOI_PKGPROTECT" => "should be moved out of an interface and made package protected",
            "MS_MUTABLE_ARRAY" => "is a mutable array",
            "MS_MUTABLE_HASHTABLE" => "is a mutable Hashtable",
            "MS_MUTABLE_COLLECTION" => "is a mutable collection",
            "MS_MUTABLE_COLLECTION_PKGPROTECT" => "is a mutable collection which should be package protected",
            "MS_CANNOT_BE_FINAL" => "isn't final and cannot be protected from malicious code",
            _ => "should be package protected",
        };
        let initializers = self.stores.iter().filter(|write| write.order.0 == Phase::StaticInit);
        let message = format!("{} {problem}", self.name);
        self.finding((rule, priority), message, first_met(initializers, visits))
    }
}

/// The load or store SpotBugs meets first in the whole run.
fn first_met<'w>(accesses: impl Iterator<Item = &'w Write>, visits: &Visits) -> Option<&'w Write> {
    accesses.min_by_key(|write| {
        (
            visits.rank(&write.by).unwrap_or((true, u32::MAX)),
            write.order,
            write.file.clone(),
        )
    })
}

impl Attributes {
    /// The names of the fields of the run's classes whose loads count: public or protected static fields, and
    /// public non-final fields of top-level classes.
    pub fn names(&self, index: &TypeIndex, classes: &HashMap<String, String>) -> &HashSet<String> {
        self.names.get_or_init(|| {
            let mut found = HashSet::new();
            for info in classes.keys().filter_map(|class| index.get(class)) {
                let plain = plain_class(info);
                let open = super::elements::counted_class(info);
                let counts = |field: &&Field| {
                    let is = |bit: u32| field.flags & bit != 0;
                    (is(flag::STATIC) && is(flag::PUBLIC | flag::PROTECTED))
                        || (plain && is(flag::PUBLIC) && !is(flag::FINAL))
                        || (open && is(flag::PUBLIC))
                        || !is(flag::STATIC | flag::FINAL)
                };
                found.extend(info.fields.iter().filter(counts).map(|field| field.name.clone()));
            }
            found
        })
    }

    pub fn note(&self, notes: Notes) {
        if !notes.writes.is_empty() {
            let mut all = self.writes.lock().expect("writes");
            for write in notes.writes {
                all.entry(write.key.clone()).or_default().push(write);
            }
        }
        if !notes.elements.is_empty() {
            let mut all = self.elements.lock().expect("elements");
            for write in notes.elements {
                all.entry(write.key.clone()).or_default().push(write);
            }
        }
        self.quiet.lock().expect("quiet").extend(notes.quiet);
    }

    pub fn settle(
        &self,
        index: &TypeIndex,
        literals: &HashSet<String>,
        visits: impl FnOnce() -> Visits,
        out: &mut Vec<Finding>,
    ) {
        let quiet = self.quiet.lock().expect("quiet");
        if quiet.is_empty() {
            return;
        }
        let writes = self.writes.lock().expect("writes");
        let elements = self.elements.lock().expect("elements");
        let visits = LazyCell::new(visits);
        let mut keys: Vec<&Key> = quiet.keys().collect();
        keys.sort();
        for key in keys {
            let Some((info, declared)) = field(index, key) else {
                continue;
            };
            let (declared_in, off) = &quiet[key];
            let judged = Judged {
                info,
                declared,
                declared_in,
                stores: writes.get(key).map_or(&[], Vec::as_slice),
                name: format!("{}.{}", binary(index, &info.name), key.1),
            };
            let on = |rule: &&'static str| !off.contains(rule);
            let elements: &[Write] = elements.get(key).map_or(&[], Vec::as_slice);
            if let Some(rule) = judged.exposed(elements).filter(on) {
                out.push(judged.report_exposed(rule, &visits));
            }
            if let Some((rule, priority)) =
                mutable_static(index, info, declared, judged.stores).filter(|(rule, _)| on(rule))
            {
                out.push(judged.report_mutable(rule, priority, &visits));
            }
            if let Some(rule) = super::unread::unread(index, literals, info, declared, judged.stores).filter(on) {
                let first = super::unread::first_store(judged.stores, &visits);
                let message = super::unread::message(rule, &judged.name);
                out.push(judged.finding((rule, 2), message, first.as_ref()));
            }
        }
    }
}

fn plain_class(info: &ClassInfo) -> bool {
    !nested(info) && !info.is_interface && info.flags & (flag::ENUM | flag::ANNOTATION) == 0
}

/// The MS_* pattern and priority of a field, from where it is stored and who reads it (measured on test code).
fn mutable_static(
    index: &TypeIndex,
    info: &ClassInfo,
    declared: &Field,
    accesses: &[Write],
) -> Option<(&'static str, u8)> {
    let is = |bit: u32| declared.flags & bit != 0;
    let read = accesses.iter().any(|access| !access.store);
    if !read || !is(flag::STATIC) || !is(flag::PUBLIC | flag::PROTECTED) || !compiled_public(index, info) {
        return None;
    }
    let initial: Vec<&Write> = accesses
        .iter()
        .filter(|access| access.store && initializes(access))
        .collect();
    let shared = Shared {
        index,
        info,
        declared,
        abroad: accesses.iter().any(|access| access.package != info.package),
        filled: matches!(declared.kind, Type::Array(_)) && !(initial.len() == 1 && initial[0].empty),
        initial,
    };
    if is(flag::FINAL) {
        return shared.constant();
    }
    let changed = accesses.iter().any(|access| access.store && !initializes(access));
    Some(shared.variable(changed))
}

/// A static field other classes can reach.
struct Shared<'s> {
    index: &'s TypeIndex,
    info: &'s ClassInfo,
    declared: &'s Field,
    /// Code of another package uses it.
    abroad: bool,
    /// An array that is not known to be empty.
    filled: bool,
    /// The stores that initialize it.
    initial: Vec<&'s Write>,
}

impl Shared<'_> {
    fn is_array(&self) -> bool {
        matches!(self.declared.kind, Type::Array(_))
    }

    fn is_table(&self) -> bool {
        self.declared.kind.name() == "java.util.Hashtable"
    }

    fn holds_primitives(&self) -> bool {
        let mut element = &self.declared.kind;
        while let Type::Array(inner) = element {
            element = inner;
        }
        matches!(element, Type::Primitive(_))
    }

    fn holds_collection(&self) -> bool {
        matches!(self.declared.kind, Type::Class(..))
            && ["java.util.Collection", "java.util.Map"]
                .iter()
                .any(|of| self.index.is_subtype(&self.declared.kind.name(), of))
            && self.initial.iter().any(|write| write.collection)
    }

    /// What is wrong with a final field. Code of another package can reach the field; for a constant of an
    /// interface the same package gets it moved out instead of made package protected.
    fn constant(&self) -> Option<(&'static str, u8)> {
        let interface = self.info.is_interface;
        if self.filled {
            return Some(match (self.abroad, interface) {
                (true, _) => ("MS_MUTABLE_ARRAY", if self.holds_primitives() { 2 } else { 1 }),
                (false, true) => ("MS_OOI_PKGPROTECT", 2),
                (false, false) => ("MS_PKGPROTECT", 2),
            });
        }
        let known_abroad = if self.is_table() {
            ("MS_MUTABLE_HASHTABLE", 2)
        } else if self.holds_collection() {
            ("MS_MUTABLE_COLLECTION", 1)
        } else {
            return None;
        };
        Some(match (self.abroad, interface) {
            (true, _) => known_abroad,
            (false, true) => ("MS_OOI_PKGPROTECT", 2),
            (false, false) => ("MS_MUTABLE_COLLECTION_PKGPROTECT", 2),
        })
    }

    /// What is wrong with a field that is not final, so the exposed kinds are priority 1 once another package
    /// reaches them. `changed` says code outside the initializers stores into it.
    fn variable(&self, changed: bool) -> (&'static str, u8) {
        let exposed = if self.is_array() {
            "MS_MUTABLE_ARRAY"
        } else {
            "MS_MUTABLE_HASHTABLE"
        };
        let object = if matches!(self.declared.kind, Type::Class(..)) {
            1
        } else {
            2
        };
        if changed {
            return match (self.abroad, self.is_array() || self.is_table()) {
                (false, _) => ("MS_PKGPROTECT", 2),
                (true, true) => (exposed, 1),
                (true, false) => ("MS_CANNOT_BE_FINAL", 2),
            };
        }
        match (self.filled || self.is_table(), self.abroad) {
            (true, true) => (exposed, 1),
            (true, false) => ("MS_FINAL_PKGPROTECT", 2),
            (false, _) if self.initial.len() > 1 => ("MS_SHOULD_BE_REFACTORED_TO_BE_FINAL", object),
            (false, _) => ("MS_SHOULD_BE_FINAL", object),
        }
    }
}
