//! What a guarded section may ask of a value (`lock_sections.rs`, #4437): a collection lookup, a string joined with `+`
//! and the methods of `Objects` run the `equals`, `hashCode` or `toString` of what they are given, which
//! may wait for anything. They keep the finding unless the value's static type shows that no such code of a stranger
//! runs: a primitive, a value class of the JDK, an enum, an array, a class or interface that leaves the method to
//! `Object` with everything below it, or a record of such values.
use super::super::super::eval::Machine;
use crate::java::types::identity;
use crate::java::types::model::{Method, OBJECT, Type, flag};

/// What a call does with a value it is given.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Ask {
    Compare,
    Print,
}

/// Lookups that compare or hash each argument they are given.
const COMPARING: &[&str] = &[
    "contains",
    "containsKey",
    "containsValue",
    "remove",
    "indexOf",
    "lastIndexOf",
    "get",
    "replace",
];

/// Calls that hash or compare their first argument: a key, and for a set or a sorted queue an element.
const KEYED: &[&str] = &["getOrDefault", "put", "putIfAbsent"];
const ADDING: &[&str] = &["add", "offer"];

/// Calls that ask the elements of a whole collection, or of the one they are given.
const WHOLE: &[&str] = &["containsAll", "removeAll", "retainAll", "equals", "hashCode"];

/// Library classes whose own methods only read the value itself.
const VALUES: &[&str] = &[
    "java.lang.String",
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Short",
    "java.lang.Character",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Float",
    "java.lang.Double",
    "java.lang.Class",
    "java.lang.StringBuilder",
    "java.lang.StringBuffer",
    "java.math.BigDecimal",
    "java.math.BigInteger",
    "java.util.UUID",
    "java.util.Locale",
    "java.util.Date",
    "java.net.URI",
    "java.io.File",
    "java.nio.file.Path",
    "java.lang.Thread",
    "java.util.concurrent.atomic.AtomicBoolean",
    "java.util.concurrent.atomic.AtomicInteger",
    "java.util.concurrent.atomic.AtomicLong",
    "java.util.concurrent.atomic.LongAdder",
];

/// The classes whose own `hashCode` and `toString` read only the object or its name.
const BASES: &[&str] = &[OBJECT, "java.lang.Record", "java.lang.Enum", "java.lang.Comparable"];

const DEEPEST: usize = 4;

impl<'a, 't> Machine<'a, 't> {
    /// Whether a call on a collection the class made itself runs no code of the values in it or handed to it.
    pub(super) fn quiet_lookup(&self, call: u32, collection: u32, name: &str) -> bool {
        let given = self.given(call);
        let all = |values: &[u32]| values.iter().all(|value| self.quiet_value(*value, Ask::Compare));
        let own = |ask: Ask| self.quiet_elements(self.node_type(collection), ask);
        if name == "toString" {
            return own(Ask::Print);
        }
        if WHOLE.contains(&name) {
            let same = |value: &u32| self.quiet_elements(self.node_type(*value), Ask::Compare);
            return own(Ask::Compare) && given.iter().all(same);
        }
        let hashed = [
            "java.util.Set",
            "java.util.PriorityQueue",
            "java.util.concurrent.PriorityBlockingQueue",
        ]
        .iter()
        .any(|kind| self.node_type_is(collection, kind, false));
        let first = &given[..given.len().min(1)];
        match name {
            "addAll" | "putAll" if hashed || name == "putAll" => own(Ask::Compare),
            _ if COMPARING.contains(&name) => all(&given),
            _ if KEYED.contains(&name) => all(first),
            _ if ADDING.contains(&name) && hashed => all(first),
            _ => true,
        }
    }

    /// Whether a static JDK call, or a call on a string, runs no code of the values it is given.
    pub(super) fn quiet_arguments(&self, call: u32, name: &str) -> bool {
        let ask = match name {
            "isNull" | "nonNull" | "requireNonNull" => return true,
            "equals" | "hash" | "hashCode" => Ask::Compare,
            _ => Ask::Print,
        };
        self.given(call).into_iter().all(|value| self.quiet_value(value, ask))
    }

    /// Whether a `+` joins no value whose `toString` is a stranger's.
    pub(super) fn quiet_join(&self, node: u32) -> bool {
        let operator = self.text_of(node, "Operator");
        let joins = matches!(operator.as_deref(), Some("+" | "+="))
            && self.class_name(self.node_type(node)).as_deref() == Some("java.lang.String");
        !joins
            || self.tree.nodes[node as usize]
                .children
                .iter()
                .all(|side| self.quiet_value(*side, Ask::Print))
    }

    fn given(&self, call: u32) -> Vec<u32> {
        let lists = self.kids_named(call, "ArgumentList");
        lists
            .first()
            .map(|list| self.tree.nodes[*list as usize].children.clone())
            .unwrap_or_default()
    }

    fn quiet_value(&self, value: u32, ask: Ask) -> bool {
        self.name(value) == "NullLiteral" || self.node_type(value).is_some_and(|kind| self.quiet_type(&kind, ask, 0))
    }

    fn quiet_elements(&self, kind: Option<Type>, ask: Ask) -> bool {
        let Some(Type::Class(_, held)) = kind else { return false };
        !held.is_empty() && held.iter().all(|held| self.quiet_type(held, ask, 0))
    }

    fn quiet_type(&self, kind: &Type, ask: Ask, depth: usize) -> bool {
        let (name, held) = match kind {
            Type::Primitive(_) | Type::Array(_) | Type::Null => return true,
            Type::Class(name, held) if depth < DEEPEST => (name.as_str(), held),
            _ => return false,
        };
        let index = self.resolver.index;
        let time = name.strip_prefix("java.time.").is_some_and(|rest| !rest.contains('.'));
        if VALUES.contains(&name) || time {
            return true;
        }
        let holds = |of: &str| name.starts_with("java.util.") && index.is_subtype(name, of);
        if holds("java.util.Collection") || holds("java.util.Map") {
            return !held.is_empty() && held.iter().all(|held| self.quiet_type(held, ask, depth + 1));
        }
        let Some(info) = index.get(name) else { return false };
        let is_enum = info.flags & flag::ENUM != 0;
        let known = match (&info.record_components, ask) {
            (Some(_), Ask::Compare) => !info
                .methods
                .iter()
                .any(|own| matches!(own.name.as_str(), "equals" | "hashCode")),
            (_, Ask::Compare) => {
                is_enum || identity::compares_identity(index, name) && self.left_to_object(name, "hashCode")
            }
            (_, Ask::Print) => (is_enum || index.from_source(name)) && self.left_to_object(name, "toString"),
        };
        let parts = info.record_components.as_deref().unwrap_or_default();
        known && parts.iter().all(|part| self.quiet_type(part, ask, depth + 1))
    }

    /// Whether a type and everything above and below it leave a method without parameters to `Object`, or to the
    /// base class of all enums or records.
    fn left_to_object(&self, name: &str, method: &str) -> bool {
        let index = self.resolver.index;
        let lineage = index.lineage(name);
        let above = lineage
            .iter()
            .map(String::as_str)
            .filter(|class| !BASES.contains(class));
        let left = std::iter::once(name).chain(above).all(|class| {
            index.get(class).is_some_and(|info| {
                let written = |own: &Method| own.name == method && own.parameters.is_empty() && !own.is_abstract;
                let generated = info.class_annotations.iter().any(|name| name.starts_with("lombok."));
                !info.methods.iter().any(written) && !generated
            })
        });
        left && !index.overridden_in_sources(name, method, 0)
    }
}
