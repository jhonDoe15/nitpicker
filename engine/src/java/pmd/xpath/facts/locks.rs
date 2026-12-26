//! `nitpicker:inMemoryLock()`: whether a `synchronized` method or block guards only the class's own state in memory,
//! the way the class guards that state everywhere, so the lock is the right tool and not a defect (#4060 #4061).
//! Two shapes qualify:
//! - a double-checked lazy initialisation of a private `volatile` field: `if (f == null) { synchronized (m) {
//!   if (f == null) { f = ...; } } }` as the only statement of each block, with the class's own instance (or its class,
//!   for a static field) as the monitor, and no other write or change of the field outside the class's construction;
//! - a section that only reads and writes private fields of its own class (primitives, boxed values, strings, and
//!   collections of `java.util` the class makes itself), calls only its own private helpers (whose bodies follow the
//!   same rule), a few pure JDK functions and the collection methods that take no function, and creates nothing.
//!   Every use of each field it touches, anywhere in the class outside construction, runs under the same monitor: in
//!   a `synchronized` method or block on it, or in a private helper every caller of which does. A field of a
//!   `java.util.concurrent` collection may also be read without it. The monitor is the class's own instance, its own
//!   class literal, or a private final field of the class; a static field needs a static monitor.
//!
//! Anything the file cannot place keeps the finding: code in a lambda, method reference or nested class runs at
//! another time, a name that a local may hide counts as unknown, and so does a field reached through another object.
use super::super::eval::Machine;
use crate::java::pmd::tree::{ROOT, Value};
use crate::java::types::model::Type;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) enum Monitor {
    This(u32),
    Class(u32),
    Field(u32),
}

/// The monitors held where some code runs; `Never` for a private helper nothing calls.
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Held {
    Never,
    Under(BTreeSet<Monitor>),
}

impl Held {
    pub(super) fn holds(&self, monitor: Monitor) -> bool {
        match self {
            Held::Never => true,
            Held::Under(all) => all.contains(&monitor),
        }
    }

    pub(super) fn meet(self, other: Held) -> Held {
        match (self, other) {
            (Held::Never, other) | (other, Held::Never) => other,
            (Held::Under(left), Held::Under(right)) => Held::Under(left.intersection(&right).copied().collect()),
        }
    }
}

/// What a field of the class is, for the lock rules.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
    Scalar,
    /// A `java.util` collection or map: whether the class makes it itself (a final field initialized with
    /// `new java.util...`), and whether that is a `java.util.concurrent` one.
    Collection {
        owned: bool,
        concurrent: bool,
    },
    Other,
}

#[derive(Clone, Copy)]
pub(super) struct Field {
    pub declaration: u32,
    pub is_static: bool,
    pub private: bool,
    pub final_: bool,
    pub volatile: bool,
    pub kind: Kind,
}

const SCALARS: &[&str] = &[
    "java.lang.String",
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Character",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
];

/// The class bodies whose own code a unit belongs to.
const BODIES: &[&str] = &["ClassBody", "EnumBody", "RecordBody"];

/// Code that runs at another time than the code around it, or in another object.
const ELSEWHERE: &[&str] = &[
    "LambdaExpression",
    "MethodReference",
    "AnonymousClassDeclaration",
    "LocalClassStatement",
];

const UNITS: &[&str] = &[
    "MethodDeclaration",
    "ConstructorDeclaration",
    "Initializer",
    "FieldDeclaration",
];

impl Machine<'_, '_> {
    pub(super) fn has_modifier(&self, id: u32, word: &str) -> bool {
        self.kids_named(id, "ModifierList").first().is_some_and(|list| {
            matches!(
                self.tree.attribute(self.file, *list, "EffectiveModifiers"),
                Some(Value::List(all)) if all.iter().any(|one| &**one == word)
            )
        })
    }

    pub(super) fn first_kid(&self, id: u32) -> Option<u32> {
        self.tree.nodes[id as usize].children.first().copied()
    }

    fn kids(&self, id: u32) -> &[u32] {
        &self.tree.nodes[id as usize].children
    }

    /// `this` with no qualifier.
    pub(super) fn bare_this(&self, id: u32) -> bool {
        self.name(id) == "ThisExpression" && self.kids(id).is_empty()
    }

    /// The class body a unit (or a field) is declared in, with the class, enum or record it belongs to.
    pub(super) fn body_of(&self, unit: u32) -> Option<(u32, u32)> {
        let body = self.parent(unit);
        if body == ROOT || !BODIES.contains(&self.name(body)) {
            return None;
        }
        Some((self.owner_of(body)?, body))
    }

    /// The nearest method, constructor, initializer or field declaration around a node, through lambdas.
    pub(super) fn nearest_unit(&self, node: u32) -> Option<u32> {
        let mut at = self.parent(node);
        while at != ROOT {
            if UNITS.contains(&self.name(at)) {
                return Some(at);
            }
            if BODIES.contains(&self.name(at)) || self.name(at) == "AnonymousClassDeclaration" {
                return None;
            }
            at = self.parent(at);
        }
        None
    }

    /// Whether `node` sits in a lambda or a method reference inside `unit`, so it runs at another time.
    pub(super) fn deferred(&self, node: u32, unit: u32) -> bool {
        let mut at = self.parent(node);
        while at != unit && at != ROOT {
            if matches!(self.name(at), "LambdaExpression" | "MethodReference") {
                return true;
            }
            at = self.parent(at);
        }
        false
    }

    /// The declaration of the field `name` declared right in `body`.
    pub(super) fn own_field(&self, body: u32, name: &str) -> Option<Field> {
        for declaration in self.kids_named(body, "FieldDeclaration") {
            for declarator in self.kids_named(declaration, "VariableDeclarator") {
                let named = self
                    .kids_named(declarator, "VariableId")
                    .iter()
                    .any(|id| self.text_of(*id, "Name").as_deref() == Some(name));
                if named {
                    return Some(self.field_facts(declaration, declarator));
                }
            }
        }
        None
    }

    fn field_facts(&self, declaration: u32, declarator: u32) -> Field {
        let final_ = self.has_modifier(declaration, "final");
        let dimensions = self
            .kids_named(declarator, "VariableId")
            .iter()
            .any(|id| !self.kids_named(*id, "ArrayDimensions").is_empty());
        let kind = self
            .kids(declaration)
            .iter()
            .copied()
            .find(|kid| matches!(self.name(*kid), "ClassType" | "PrimitiveType" | "ArrayType"))
            .and_then(|written| self.node_type(written));
        let kind = match kind {
            _ if dimensions => Kind::Other,
            Some(Type::Primitive(_)) => Kind::Scalar,
            Some(Type::Class(name, _)) if SCALARS.contains(&name.as_str()) => Kind::Scalar,
            Some(Type::Class(name, _)) if name.starts_with("java.util.") => {
                let made = self
                    .kids_named(declarator, "ConstructorCall")
                    .first()
                    .and_then(|call| Self::class_name(self.node_type(*call)));
                let collection = |id: u32| {
                    self.node_type_is(id, "java.util.Collection", false)
                        || self.node_type_is(id, "java.util.Map", false)
                };
                match made {
                    Some(made) if blocking(&made) => Kind::Other,
                    Some(made)
                        if made.starts_with("java.util.")
                            && self
                                .kids_named(declarator, "ConstructorCall")
                                .iter()
                                .all(|call| collection(*call)) =>
                    {
                        Kind::Collection {
                            owned: final_,
                            concurrent: made.starts_with("java.util.concurrent."),
                        }
                    }
                    _ => Kind::Other,
                }
            }
            _ => Kind::Other,
        };
        Field {
            declaration,
            is_static: self.flag_of(declaration, "Static"),
            private: self.text_of(declaration, "Visibility").as_deref() == Some("private"),
            final_,
            volatile: self.has_modifier(declaration, "volatile"),
            kind,
        }
    }

    /// The monitor a `synchronized` method holds.
    pub(super) fn method_monitor(&self, method: u32) -> Option<Monitor> {
        if self.name(method) != "MethodDeclaration" || !self.has_modifier(method, "synchronized") {
            return None;
        }
        let (owner, _) = self.body_of(method)?;
        Some(if self.flag_of(method, "Static") {
            Monitor::Class(owner)
        } else {
            Monitor::This(owner)
        })
    }

    /// The monitor a `synchronized` block locks, when it is one of the class's own: `this`, the class literal of the
    /// class itself, or a private final field of the class that no local hides.
    pub(super) fn block_monitor(&self, statement: u32) -> Option<Monitor> {
        let unit = self.nearest_unit(statement)?;
        let (owner, body) = self.body_of(unit)?;
        let lock = self.first_kid(statement)?;
        let field = |name: &str| {
            self.own_field(body, name)
                .filter(|field| field.private && field.final_)
                .map(|field| Monitor::Field(field.declaration))
        };
        match self.name(lock) {
            "ThisExpression" if self.bare_this(lock) => Some(Monitor::This(owner)),
            "ClassLiteral" => {
                let named = self
                    .first_kid(lock)
                    .and_then(|kind| Self::class_name(self.node_type(kind)))?;
                (Some(named) == Self::class_name(self.node_type(owner))).then_some(Monitor::Class(owner))
            }
            "VariableAccess" => {
                let name = self.text_of(lock, "Name")?;
                if self.hides(unit, &name) { None } else { field(&name) }
            }
            "FieldAccess" if self.first_kid(lock).is_some_and(|receiver| self.bare_this(receiver)) => {
                field(&self.text_of(lock, "Name")?)
            }
            _ => None,
        }
    }

    pub(super) fn static_monitor(&self, monitor: Monitor) -> bool {
        match monitor {
            Monitor::This(_) => false,
            Monitor::Class(_) => true,
            Monitor::Field(declaration) => self.flag_of(declaration, "Static"),
        }
    }

    /// The monitors held by the code a node runs in, up to its unit, with the unit; `None` inside code that runs at
    /// another time.
    pub(super) fn held_around(&self, node: u32) -> Option<(u32, BTreeSet<Monitor>)> {
        let mut monitors = BTreeSet::new();
        let mut at = node;
        loop {
            let up = self.parent(at);
            if up == ROOT || ELSEWHERE.contains(&self.name(up)) || BODIES.contains(&self.name(up)) {
                return None;
            }
            match self.name(up) {
                "SynchronizedStatement" if self.first_kid(up) != Some(at) => {
                    if let Some(monitor) = self.block_monitor(up) {
                        monitors.insert(monitor);
                    }
                }
                name if UNITS.contains(&name) => {
                    monitors.extend(self.method_monitor(up));
                    return Some((up, monitors));
                }
                _ => {}
            }
            at = up;
        }
    }

    /// `nitpicker:inMemoryLock()` on a `synchronized` method or block.
    pub fn in_memory_lock(&self, node: u32) -> bool {
        match self.name(node) {
            "MethodDeclaration" => {
                let Some(monitor) = self.method_monitor(node) else {
                    return false;
                };
                self.kids_named(node, "Block")
                    .first()
                    .is_some_and(|block| self.guards_memory(node, *block, monitor))
            }
            "SynchronizedStatement" => {
                let Some(monitor) = self.block_monitor(node) else {
                    return false;
                };
                let Some(block) = self.kids(node).get(1).copied() else {
                    return false;
                };
                self.lazy_init(node, block, monitor) || self.guards_memory(node, block, monitor)
            }
            _ => false,
        }
    }
}

/// A `java.util.concurrent` queue whose `put` or `take` waits for another thread.
fn blocking(made: &str) -> bool {
    made.starts_with("java.util.concurrent.")
        && ["Blocking", "SynchronousQueue", "DelayQueue", "TransferQueue"]
            .iter()
            .any(|kind| made.contains(kind))
}
