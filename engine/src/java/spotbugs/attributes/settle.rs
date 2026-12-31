//! Decides the field patterns once every file is read; `unset`, `unread` and `masked` describe theirs. Measured on test
//! code:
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
use crate::java::types::project::JavaProject;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

pub type Key = (String, String);

#[derive(Default)]
pub struct Attributes {
    writes: Mutex<HashMap<Key, Vec<Write>>>,
    elements: Mutex<HashMap<Key, Vec<Write>>>,
    quiet: Mutex<HashMap<Key, (String, Vec<&'static str>)>>,
    unset: Mutex<HashMap<Key, Vec<Option<Finding>>>>,
    /// The fields generated code gives a value.
    given: Mutex<HashSet<Key>>,
    unsure: Mutex<HashSet<String>>,
    annotated: Mutex<HashSet<String>>,
    transient: Mutex<HashSet<Key>>,
    names: OnceLock<HashSet<String>>,
}

/// The binary name and file of a class of the run.
pub fn binary(index: &TypeIndex, class: &str) -> String {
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

/// A finding on a load or store, else on no line of the file that declares the field. A load or store in a file of
/// another package adds that package to the place after a `|`.
fn finding(
    rule: &str,
    message: String,
    at: Result<&Write, &String>,
    place: String,
    priority: u8,
    argument: String,
    package: &str,
) -> Finding {
    let (file, line, place) = match at {
        Ok(write) if write.package != package => (write.file.clone(), write.line, format!("{place}|{}", write.package)),
        Ok(write) => (write.file.clone(), write.line, place),
        Err(declared) => (declared.clone(), 0, place),
    };
    Finding {
        file,
        line,
        column: 1,
        rule: rule.to_string(),
        message,
        symbol: Some(place),
        priority: Some(priority),
        arguments: Some(vec![argument]),
        end: None,
    }
}

impl Attributes {
    /// The names of the fields of the run's classes whose loads count: every field that is not final, and public or
    /// protected static fields.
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
                        || !is(flag::FINAL)
                };
                found.extend(info.fields.iter().filter(counts).map(|field| field.name.clone()));
                found.extend(super::masked::hiding(index, info).cloned());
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
        self.unsure.lock().expect("unsure").extend(notes.unsure);
        self.annotated.lock().expect("annotated").extend(notes.annotated);
        self.transient.lock().expect("transient").extend(notes.transient);
        if !notes.unset.is_empty() {
            let mut all = self.unset.lock().expect("unset");
            for (key, finding) in notes.unset {
                all.entry(key).or_default().push(finding);
            }
        }
    }

    /// Notes the fields a file gives a value that SpotBugs does not read, such as generated code.
    pub fn note_given(&self, notes: Notes) {
        let stores = notes.writes.into_iter().filter(|write| write.gives() && !write.null);
        self.given.lock().expect("given").extend(stores.map(|write| write.key));
        self.unsure.lock().expect("unsure").extend(notes.unsure);
    }

    pub fn settle(&self, project: &JavaProject, visits: impl FnOnce() -> Visits, out: &mut Vec<Finding>) {
        let (index, literals) = (&project.index, &project.literals);
        let quiet = self.quiet.lock().expect("quiet");
        if quiet.is_empty() {
            return;
        }
        let writes = self.writes.lock().expect("writes");
        let elements = self.elements.lock().expect("elements");
        let mut derefs = self.unset.lock().expect("unset");
        let unsure = self.unsure.lock().expect("unsure");
        let given = self.given.lock().expect("given");
        let unset = super::unset::few(
            index,
            quiet
                .keys()
                .filter(|key| !unsure.contains(&key.1) && !given.contains(key))
                .filter_map(|key| {
                    let (_, declared) = field(index, key)?;
                    let accesses: &[Write] = writes.get(key).map_or(&[], Vec::as_slice);
                    Some((key.clone(), super::unset::unset(index, declared, accesses)?))
                })
                .collect(),
        );
        let unset = super::filled::left_unset(project, &self.annotated.lock().expect("annotated"), unset);
        let transient = self.transient.lock().expect("transient");
        let masked = super::masked::Run {
            index,
            writes: &writes,
            transient: &transient,
        };
        let mut visits = Some(visits);
        let mut ranked: Option<Visits> = None;
        let mut keys: Vec<&Key> = quiet.keys().collect();
        keys.sort();
        for key in keys {
            let Some((info, declared)) = field(index, key) else {
                continue;
            };
            let (declared_in, off) = &quiet[key];
            let stores: &[Write] = writes.get(key).map_or(&[], Vec::as_slice);
            let name = format!("{}.{}", binary(index, &info.name), key.1);
            let place = format!("member:{name}");
            if !off.contains(&super::masked::PATTERN) {
                out.extend(masked.masks(info, declared, |key| quiet.get(key).map(|(file, _)| file)));
            }
            let is = |bit: u32| declared.flags & bit != 0;
            let mut first_of = |accesses: &mut dyn Iterator<Item = &Write>| {
                let visits = ranked.get_or_insert_with(|| (visits.take().expect("visits once"))());
                let rank = |write: &Write| {
                    (
                        visits.rank(&write.by).unwrap_or((true, u32::MAX)),
                        write.order,
                        write.file.clone(),
                    )
                };
                accesses.min_by_key(|write| rank(write)).cloned()
            };
            let primitive = plain_class(info) && is(flag::PUBLIC) && !is(flag::FINAL);
            let element_stores: &[Write] = elements.get(key).map_or(&[], Vec::as_slice);
            if let Some(rule) = super::elements::decide(info, declared, stores, element_stores, primitive)
                .filter(|rule| !off.contains(rule))
            {
                let first = first_of(&mut stores.iter());
                let first = first.as_ref().ok_or(declared_in);
                let message = if rule == super::elements::ARRAY {
                    format!(
                        "Array-type field {name} is public, which makes it too exposed. Consider making it private to limit external accessibility."
                    )
                } else {
                    format!(
                        "Primitive field {name} is public and set from inside the class, which makes it too exposed. Consider making it private to limit external accessibility."
                    )
                };
                out.push(finding(
                    rule,
                    message,
                    first,
                    place.clone(),
                    2,
                    name.clone(),
                    &info.package,
                ));
            }
            if let Some((rule, priority)) =
                mutable_static(index, info, declared, stores).filter(|(rule, _)| !off.contains(rule))
            {
                let first = first_of(&mut stores.iter().filter(|write| write.order.0 == Phase::StaticInit));
                let first = first.as_ref().ok_or(declared_in);
                let message = match rule {
                    "MS_SHOULD_BE_FINAL" => format!("{name} isn't final but should be"),
                    "MS_SHOULD_BE_REFACTORED_TO_BE_FINAL" => {
                        format!("{name} isn't final but should be refactored to be so")
                    }
                    "MS_FINAL_PKGPROTECT" => format!("{name} should be both final and package protected"),
                    "MS_OOI_PKGPROTECT" => {
                        format!("{name} should be moved out of an interface and made package protected")
                    }
                    "MS_MUTABLE_ARRAY" => format!("{name} is a mutable array"),
                    "MS_MUTABLE_HASHTABLE" => format!("{name} is a mutable Hashtable"),
                    "MS_MUTABLE_COLLECTION" => format!("{name} is a mutable collection"),
                    "MS_MUTABLE_COLLECTION_PKGPROTECT" => {
                        format!("{name} is a mutable collection which should be package protected")
                    }
                    "MS_CANNOT_BE_FINAL" => format!("{name} isn't final and cannot be protected from malicious code"),
                    _ => format!("{name} should be package protected"),
                };
                out.push(finding(
                    rule,
                    message,
                    first,
                    place.clone(),
                    priority,
                    name.clone(),
                    &info.package,
                ));
            }
            if let Some(kind) = unset.get(key) {
                let found = derefs.remove(key).unwrap_or_default();
                let readers = found.len();
                out.extend(super::unset::reported(index, info, declared, found));
                if let Some((rule, priority)) =
                    super::unset::shown(index, literals, info, declared, *kind, readers, stores)
                        .filter(|(rule, _)| !off.contains(rule))
                {
                    let visits = ranked.get_or_insert_with(|| (visits.take().expect("visits once"))());
                    let first = super::unread::first(stores.iter(), visits);
                    out.push(finding(
                        rule,
                        super::unset::message(rule, &name),
                        first.as_ref().ok_or(declared_in),
                        place.clone(),
                        priority,
                        name.clone(),
                        &info.package,
                    ));
                }
            }
            if let Some(rule) =
                super::unread::unread(index, literals, info, declared, stores).filter(|rule| !off.contains(rule))
            {
                let first = super::unread::first_store(
                    stores,
                    ranked.get_or_insert_with(|| (visits.take().expect("visits once"))()),
                );
                let first = first.as_ref().ok_or(declared_in);
                let message = super::unread::message(rule, &name);
                out.push(finding(
                    rule,
                    message,
                    first,
                    place.clone(),
                    2,
                    name.clone(),
                    &info.package,
                ));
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
    let abroad = accesses.iter().any(|access| access.package != info.package);
    let stores: Vec<&Write> = accesses.iter().filter(|access| access.store).collect();
    if !read || !is(flag::STATIC) || !is(flag::PUBLIC | flag::PROTECTED) || !compiled_public(index, info) {
        return None;
    }
    let initial: Vec<&&Write> = stores.iter().filter(|write| initializes(write)).collect();
    let array = matches!(declared.kind, Type::Array(_));
    let table = declared.kind.name() == "java.util.Hashtable";
    let empty = array && initial.len() == 1 && initial[0].empty;
    let mut element = &declared.kind;
    while let Type::Array(inner) = element {
        element = inner;
    }
    let primitive = matches!(element, Type::Primitive(_));
    // Code of another package can reach the field; for a constant of an interface the same package gets it
    // moved out instead of made package protected.
    let protect = if info.is_interface {
        "MS_OOI_PKGPROTECT"
    } else {
        "MS_PKGPROTECT"
    };
    if is(flag::FINAL) {
        if array && !empty {
            return Some(if abroad {
                ("MS_MUTABLE_ARRAY", if primitive { 2 } else { 1 })
            } else {
                (protect, 2)
            });
        }
        if table {
            return Some(if abroad {
                ("MS_MUTABLE_HASHTABLE", 2)
            } else if info.is_interface {
                (protect, 2)
            } else {
                ("MS_MUTABLE_COLLECTION_PKGPROTECT", 2)
            });
        }
        let collection = matches!(declared.kind, Type::Class(..))
            && ["java.util.Collection", "java.util.Map"]
                .iter()
                .any(|of| index.is_subtype(&declared.kind.name(), of))
            && initial.iter().any(|write| write.collection);
        return collection.then_some(if abroad {
            ("MS_MUTABLE_COLLECTION", 1)
        } else if info.is_interface {
            (protect, 2)
        } else {
            ("MS_MUTABLE_COLLECTION_PKGPROTECT", 2)
        });
    }
    let exposed = (array && !empty) || table;
    // Non-final, so the exposed kinds are priority 1 once another package reaches them.
    let abroad_kind = if array {
        "MS_MUTABLE_ARRAY"
    } else {
        "MS_MUTABLE_HASHTABLE"
    };
    if stores.iter().any(|write| !initializes(write)) {
        return Some(if !abroad {
            ("MS_PKGPROTECT", 2)
        } else if array || table {
            (abroad_kind, 1)
        } else {
            ("MS_CANNOT_BE_FINAL", 2)
        });
    }
    if exposed {
        return Some(if abroad {
            (abroad_kind, 1)
        } else {
            ("MS_FINAL_PKGPROTECT", 2)
        });
    }
    let object = matches!(declared.kind, Type::Class(..));
    if initial.len() > 1 {
        return Some(("MS_SHOULD_BE_REFACTORED_TO_BE_FINAL", if object { 1 } else { 2 }));
    }
    Some(("MS_SHOULD_BE_FINAL", if object { 1 } else { 2 }))
}
