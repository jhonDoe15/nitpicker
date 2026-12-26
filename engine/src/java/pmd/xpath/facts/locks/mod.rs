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

mod fields;
mod lazy;
mod sections;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Monitor {
    This(u32),
    Class(u32),
    Field(u32),
}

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
    fn has_modifier(&self, id: u32, word: &str) -> bool {
        self.kids_named(id, "ModifierList").first().is_some_and(|list| {
            matches!(
                self.tree.attribute(self.file, *list, "EffectiveModifiers"),
                Some(Value::List(all)) if all.iter().any(|one| &**one == word)
            )
        })
    }

    fn first_kid(&self, id: u32) -> Option<u32> {
        self.tree.nodes[id as usize].children.first().copied()
    }

    fn only_kid(&self, id: u32) -> Option<u32> {
        match self.kids(id) {
            [only] => Some(*only),
            _ => None,
        }
    }

    fn kids(&self, id: u32) -> &[u32] {
        &self.tree.nodes[id as usize].children
    }

    /// `this` with no qualifier.
    fn bare_this(&self, id: u32) -> bool {
        self.name(id) == "ThisExpression" && self.kids(id).is_empty()
    }

    /// The class body a unit (or a field) is declared in, with the class, enum or record it belongs to.
    fn body_of(&self, unit: u32) -> Option<(u32, u32)> {
        let body = self.parent(unit);
        if body == ROOT || !BODIES.contains(&self.name(body)) {
            return None;
        }
        Some((self.owner_of(body)?, body))
    }

    /// The nearest method, constructor, initializer or field declaration around a node, through lambdas.
    fn nearest_unit(&self, node: u32) -> Option<u32> {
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
    fn deferred(&self, node: u32, unit: u32) -> bool {
        let mut at = self.parent(node);
        while at != unit && at != ROOT {
            if matches!(self.name(at), "LambdaExpression" | "MethodReference") {
                return true;
            }
            at = self.parent(at);
        }
        false
    }

    /// Code that builds the object (or the class, for a static field) before anyone else can see it.
    fn constructs(&self, unit: u32, is_static: bool) -> bool {
        match self.name(unit) {
            "ConstructorDeclaration" => !is_static,
            "Initializer" | "FieldDeclaration" => self.flag_of(unit, "Static") == is_static,
            _ => false,
        }
    }

    /// Whether an access in `unit` names a field of the object itself: `this.name`, or a bare name no local hides.
    fn on_own_object(&self, access: u32, unit: u32, name: &str) -> bool {
        match self.name(access) {
            "VariableAccess" => !self.hides(unit, name),
            _ => self.first_kid(access).is_some_and(|receiver| self.bare_this(receiver)),
        }
    }

    /// The monitor a `synchronized` method holds.
    fn method_monitor(&self, method: u32) -> Option<Monitor> {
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
    fn block_monitor(&self, statement: u32) -> Option<Monitor> {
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

    fn static_monitor(&self, monitor: Monitor) -> bool {
        match monitor {
            Monitor::This(_) => false,
            Monitor::Class(_) => true,
            Monitor::Field(declaration) => self.flag_of(declaration, "Static"),
        }
    }

    /// `nitpicker:inMemoryLock()` on a `synchronized` method or block.
    pub fn in_memory_lock(&self, node: u32) -> bool {
        match self.name(node) {
            "MethodDeclaration" => {
                let block = self.kids_named(node, "Block").first().copied();
                let locked = self.method_monitor(node).zip(block);
                locked.is_some_and(|(monitor, block)| self.guards_memory(node, block, monitor))
            }
            "SynchronizedStatement" => {
                let locked = self.block_monitor(node).zip(self.kids(node).get(1).copied());
                locked.is_some_and(|(monitor, block)| {
                    self.lazy_init(node, block, monitor) || self.guards_memory(node, block, monitor)
                })
            }
            _ => false,
        }
    }
}
