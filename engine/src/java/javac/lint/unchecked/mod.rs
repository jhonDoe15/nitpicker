//! `unchecked`: what javac reports as unchecked casts, varargs of a type that is not reifiable, and unchecked
//! conversions and calls. The engine reports the casts (`casts`), the varargs (`varargs`), and the uses of values of a
//! raw type (`uses`) it can decide. `gate` hands the file back to javac at the first use it cannot, or when a type it
//! would need is not known.
pub mod casts;
mod gate;
mod uses;
mod values;
pub(crate) mod varargs;

use super::Lint;
use super::cast::{generic_outer, unknown};
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub const UNCHECKED: &str = "unchecked";

/// The rule's view of a file: the lint state and a resolver that keeps type variables.
pub struct Unchecked<'a, 'r> {
    pub lint: &'a Lint<'a>,
    pub resolver: &'a Resolver<'r>,
    inherits: RefCell<HashMap<String, bool>>,
    /// The calls reported for an argument that needs an unchecked conversion.
    applied: RefCell<HashSet<usize>>,
    /// The nodes reported for an unchecked conversion, which javac gives once each.
    converted: RefCell<HashSet<usize>>,
}

pub fn check(lint: &Lint) {
    let resolver = lint.resolver.linting();
    let unchecked = Unchecked {
        lint,
        resolver: &resolver,
        inherits: RefCell::default(),
        applied: RefCell::default(),
        converted: RefCell::default(),
    };
    varargs::declarations(&unchecked);
    casts::check(&unchecked);
    varargs::calls(&unchecked);
    varargs::implicit(&unchecked);
    gate::check(&unchecked);
}

impl Unchecked<'_, '_> {
    pub fn hand_back(&self, node: Node, why: &str) {
        self.lint.hand_back(&[UNCHECKED], node, why);
    }

    pub fn conversion(&self, at: Node) {
        if self.converted.borrow_mut().insert(at.id()) {
            self.lint
                .report(casts::line_at(at), UNCHECKED, "unchecked conversion".to_string());
        }
    }

    pub fn handed(&self) -> bool {
        self.lint.handed(UNCHECKED)
    }

    /// A type the engine knows in full: every class named, no intersection, no inner class of a generic class.
    pub fn known(&self, kind: &Type) -> bool {
        !unknown(kind) && !generic_outer(self.lint, kind) && self.named(kind)
    }

    fn named(&self, kind: &Type) -> bool {
        match kind {
            Type::Class(name, arguments) => {
                self.lint.index.get(name).is_some() && arguments.iter().all(|argument| self.named(argument))
            }
            Type::Array(element) | Type::Bounded(_, element) => self.named(element),
            _ => true,
        }
    }

    /// Holds a raw type anywhere: at the top, in a type argument, as an array element or a wildcard bound.
    pub fn holds_raw(&self, kind: &Type) -> bool {
        match kind {
            Type::Class(name, arguments) => {
                (arguments.is_empty() && self.lint.index.generic(name))
                    || arguments.iter().any(|argument| self.holds_raw(argument))
            }
            Type::Array(element) | Type::Bounded(_, element) => self.holds_raw(element),
            _ => false,
        }
    }

    /// Whether a value of this type is fine for the gate: known, with no raw type in it, and no class that inherits
    /// from a raw type at its top.
    pub fn clean(&self, kind: &Type) -> bool {
        self.known(kind) && !self.holds_raw(kind) && !self.top_inherits_raw(kind)
    }

    pub fn top_inherits_raw(&self, kind: &Type) -> bool {
        match kind {
            Type::Class(name, _) => self.inherits_raw(name),
            Type::Array(element) => self.top_inherits_raw(element),
            _ => false,
        }
    }

    /// The class, or a class it extends or implements, names a raw type among its supertypes, or a supertype is not
    /// known: members reached through it can then be unchecked.
    pub fn inherits_raw(&self, class: &str) -> bool {
        if let Some(known) = self.inherits.borrow().get(class) {
            return *known;
        }
        let index = self.lint.index;
        let lineage = index.lineage(class);
        let found = !index.complete(class)
            || std::iter::once(class)
                .chain(lineage.iter().map(String::as_str))
                .any(|name| {
                    index
                        .get(name)
                        .is_none_or(|info| info.generic_supers.iter().any(|kind| self.holds_raw(kind)))
                });
        self.inherits.borrow_mut().insert(class.to_string(), found);
        found
    }
}

const OBJECT_BOUND_UNBOUNDED_FROM: u32 = 21;

/// javac's reifiable types: primitives, classes with no type arguments or only `?`, and arrays of those.
pub fn reifiable(kind: &Type) -> bool {
    match kind {
        Type::Primitive(_) | Type::Null => true,
        Type::Class(_, arguments) => arguments.iter().all(unbounded),
        Type::Array(element) => reifiable(element),
        Type::Variable(_) | Type::Wildcard | Type::Bounded(..) => false,
    }
}

/// A cast target javac checks as reifiable: its class type arguments count `? extends Object` as `?` on every javac,
/// while an array element is the reifiable check of the javac.
pub fn cast_reifiable(kind: &Type) -> bool {
    match kind {
        Type::Class(_, arguments) => arguments
            .iter()
            .all(|argument| matches!(argument, Type::Wildcard) || object_bound(argument)),
        _ => reifiable(kind),
    }
}

fn object_bound(argument: &Type) -> bool {
    matches!(
        argument,
        Type::Bounded(false, bound)
            if matches!(
                bound.as_ref(),
                Type::Class(name, arguments) if name == crate::java::types::model::OBJECT && arguments.is_empty()
            )
    )
}

/// `?`, or `? extends Object`, which javac 21 and later take as the same and javac 17 does not.
pub fn unbounded(argument: &Type) -> bool {
    match argument {
        Type::Wildcard => true,
        bounded @ Type::Bounded(..) => object_bound_unbounded() && object_bound(bounded),
        _ => false,
    }
}

/// Whether the javac takes `? extends Object` as `?`: from 21, and when the JDK's major is unknown.
pub fn object_bound_unbounded() -> bool {
    let major = crate::java::types::project::jdk_major();
    major == 0 || major >= OBJECT_BOUND_UNBOUNDED_FROM
}

/// An array type whose element class has a `? extends Object` argument, at any depth of the array.
pub fn object_bound_array(kind: &Type) -> bool {
    match kind {
        Type::Array(element) => match element.as_ref() {
            Type::Class(_, arguments) => arguments.iter().any(object_bound),
            inner => object_bound_array(inner),
        },
        _ => false,
    }
}

/// Whether the modifiers of a declaration carry `@SafeVarargs`.
pub fn safe_varargs(lint: &Lint, declaration: Node) -> bool {
    let Some(modifiers) = crate::engine::source::children(declaration)
        .into_iter()
        .find(|part| part.kind() == "modifiers")
    else {
        return false;
    };
    crate::engine::source::children(modifiers).into_iter().any(|part| {
        matches!(part.kind(), "marker_annotation" | "annotation")
            && part
                .child_by_field_name("name")
                .is_some_and(|name| matches!(lint.file.text_of(name), "SafeVarargs" | "java.lang.SafeVarargs"))
    })
}
