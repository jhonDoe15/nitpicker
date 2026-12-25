//! An exception as the rule follows it, and what a `throw` in the code throws.
use crate::java::bytecode::code::Operand;
use crate::java::bytecode::code::opcodes::{ACONST_NULL, CHECKCAST, NEW};
use crate::java::bytecode::descriptor::{self, object_name};
use crate::java::effects::classes::index::ClassIndex;
use crate::java::effects::flow::method::{MethodFlow, Sources};
use crate::java::effects::flow::origins::Origins;
use crate::java::effects::flow::program::Program;
use std::rc::Rc;
use std::sync::Arc;

pub const RUNTIME: &str = "java/lang/RuntimeException";
const ANY: &str = "java/lang/Throwable";
/// Kinds that say nothing about which exception it is.
const BROAD: &[&str] = &[ANY, "java/lang/Exception", "java/lang/Error", RUNTIME];
/// The failures a query has and a write does not.
const OF_A_READ: &[&str] = &[
    "/persistence/NoResultException",
    "/persistence/NonUniqueResultException",
    "/IncorrectResultSizeDataAccessException",
    "/EmptyResultDataAccessException",
];
/// The failures of JPA that leave the transaction as it is.
const HARMLESS: &[&str] = &[
    "/persistence/LockTimeoutException",
    "/persistence/QueryTimeoutException",
];

/// Packages that many libraries share.
const GROUPS: &[&str] = &["org/springframework/", "org/apache/"];

/// How much is known about the class of an exception besides `Exc::kind`.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum Known {
    /// It is that class.
    Exactly,
    /// It is that class or one below it, and nothing shows which ones there are.
    AtLeast,
    /// Any class below it that the library of this name throws.
    AnyOf(Arc<str>),
}

/// An exception that can be raised. `marked` holds the calls down to the one that marked the transaction; `at` is
/// the call inside a function object where that happened. `direct` when no proxy has seen it yet.
#[derive(Clone)]
pub struct Exc {
    pub kind: Arc<str>,
    pub known: Known,
    pub direct: bool,
    pub marked: Option<Rc<Vec<String>>>,
    pub at: Option<(Rc<MethodFlow>, usize)>,
}

/// The package that tells a library from others: a group with many libraries needs one name more.
fn library(class: &str) -> Arc<str> {
    let names = if GROUPS.iter().any(|group| class.starts_with(group)) {
        2
    } else {
        1
    };
    let end = class
        .match_indices('/')
        .nth(names)
        .map_or(class.len(), |(at, _)| at + 1);
    Arc::from(&class[..end])
}

impl Exc {
    fn new(kind: &str, known: Known) -> Exc {
        Exc {
            kind: Arc::from(kind),
            known,
            direct: true,
            marked: None,
            at: None,
        }
    }

    pub fn exactly(kind: &str) -> Exc {
        Exc::new(kind, Known::Exactly)
    }

    pub fn at_least(kind: &str) -> Exc {
        Exc::new(kind, Known::AtLeast)
    }

    /// Some exception of this kind that code of the library of `class` throws.
    pub fn from_library(kind: &str, class: &str) -> Exc {
        Exc::new(kind, Known::AnyOf(library(class)))
    }

    pub fn open(&self) -> bool {
        self.known != Known::Exactly
    }

    /// Whether the exception can be of the `caught` class, which is below its kind. A class of the project is not
    /// something a library throws, and what a method only declares does not show what really arrives.
    pub fn may_be(&self, index: &ClassIndex, caught: &str) -> bool {
        let Known::AnyOf(library) = &self.known else {
            return false;
        };
        let listed = |names: &[&str]| names.iter().any(|end| caught.ends_with(end));
        !index.is_project(caught)
            && index.is_subtype(caught, &self.kind)
            && (!BROAD.contains(&&*self.kind) || caught.starts_with(&**library))
            && !(self.marked.is_some() && (listed(OF_A_READ) || (self.direct && listed(HARMLESS))))
    }
}

/// What a library method that declares this exception can throw. `throws Exception`, as on `Callable`, names no
/// failure that is known to happen.
pub fn declared_by(kind: &str, owner: &str) -> Option<Exc> {
    (!BROAD.contains(&kind)).then(|| Exc::from_library(kind, owner))
}

/// Adds the exception unless one like it is there.
pub fn add(found: &mut Vec<Exc>, exc: Exc) {
    let same =
        |one: &Exc| one.kind == exc.kind && one.known == exc.known && one.marked.is_some() == exc.marked.is_some();
    if !found.iter().any(same) {
        found.push(exc);
    }
}

/// The class the code gives an exception: that of a cast, a field, a parameter or the method that made it.
fn declared(program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> Option<String> {
    if let [source] = value.unwrap_or_default()
        && let Some(Operand::Type(kind)) = flow.insn(*source as usize).map(|insn| &insn.operand)
        && flow.is(*source as usize, CHECKCAST)
    {
        return Some(kind.to_string());
    }
    let identity = Origins::new(flow).identity(value);
    let kind = match (identity.terminals.items(), identity.parameters.items()) {
        ([source], []) => {
            let source = *source as usize;
            let made = flow
                .call(source)
                .and_then(|call| object_name(descriptor::returns(&call.desc)));
            made.or_else(|| flow.field(source).and_then(|field| object_name(&field.desc)))
        }
        ([], [slot]) => {
            let kinds = descriptor::arguments(&flow.def().desc);
            let position = (0..kinds.len()).find(|position| flow.parameter_slot(*position) == *slot);
            position.and_then(|position| object_name(kinds[position]))
        }
        _ => None,
    };
    kind.filter(|kind| program.index.is_subtype(kind, ANY))
        .map(String::from)
}

/// Whether the value is an exception: one the method caught, one it makes or one it was given.
pub fn is_one(program: &Program, flow: &MethodFlow, value: Option<Sources<'_>>) -> bool {
    let identity = Origins::new(flow).identity(value);
    let made = |source: &u32| match flow.insn(*source as usize).map(|insn| (insn.opcode, &insn.operand)) {
        Some((NEW, Operand::Type(kind))) => program.index.is_subtype(kind, ANY),
        _ => false,
    };
    let caught = identity.terminals.is_empty() && identity.parameters.is_empty();
    caught || identity.terminals.items().iter().any(made) || declared(program, flow, value).is_some()
}

/// What an `athrow` throws: the object it just made, else the one that was `caught`, else what the code says about
/// its class. `None` when it passes on what the method caught and nothing is known to arrive.
pub fn thrown(program: &Program, flow: &MethodFlow, at: usize, caught: Option<&Exc>) -> Option<Exc> {
    let identity = Origins::new(flow).identity(flow.top(at));
    let made = |source: &u32| match flow.insn(*source as usize).map(|insn| (insn.opcode, &insn.operand)) {
        Some((NEW, Operand::Type(kind))) => Some(Exc::exactly(kind)),
        _ => None,
    };
    if let Some(found) = identity.terminals.items().iter().find_map(made) {
        return Some(found);
    }
    let only_null = identity
        .terminals
        .items()
        .iter()
        .all(|source| flow.is(*source as usize, ACONST_NULL));
    if only_null && identity.parameters.is_empty() {
        return caught.cloned();
    }
    match (declared(program, flow, flow.top(at)), caught) {
        (None, Some(caught)) => Some(caught.clone()),
        (kind, _) => Some(Exc::at_least(kind.as_deref().unwrap_or(ANY))),
    }
}
