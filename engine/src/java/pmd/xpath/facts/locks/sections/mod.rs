//! The second shape of `nitpicker:inMemoryLock()` (`locks/mod.rs`): what a guarded section may do, and whether the class
//! guards each field the section touches the same way everywhere.
mod held;
mod quiet_values;

use super::super::changes::Use;
use super::Monitor;
use super::fields::{Field, Kind};
use crate::java::pmd::xpath::eval::Machine;
use crate::java::types::model::Type;
use held::Guard;
use std::collections::HashSet;

/// Collection calls that take no function and hand out nothing that could change the collection.
const COLLECTION_CALLS: &[&str] = &[
    "add",
    "addAll",
    "put",
    "putAll",
    "putIfAbsent",
    "remove",
    "removeAll",
    "retainAll",
    "clear",
    "offer",
    "offerFirst",
    "offerLast",
    "push",
    "pop",
    "poll",
    "pollFirst",
    "pollLast",
    "addFirst",
    "addLast",
    "removeFirst",
    "removeLast",
    "replace",
    "get",
    "getOrDefault",
    "contains",
    "containsKey",
    "containsValue",
    "containsAll",
    "isEmpty",
    "size",
    "equals",
    "hashCode",
    "toString",
    "indexOf",
    "lastIndexOf",
    "peek",
    "peekFirst",
    "peekLast",
    "element",
    "first",
    "last",
    "getFirst",
    "getLast",
    "firstKey",
    "lastKey",
];

/// Static JDK calls that only compute a value.
const PURE: &[(&str, &[&str])] = &[
    ("java.lang.Math", &[]),
    ("java.lang.System", &["currentTimeMillis", "nanoTime"]),
    (
        "java.util.Objects",
        &[
            "equals",
            "hash",
            "hashCode",
            "isNull",
            "nonNull",
            "requireNonNull",
            "toString",
        ],
    ),
];

/// What a section touches, found while walking it.
struct Section<'m, 'a, 'b> {
    machine: &'m Machine<'a, 'b>,
    body: u32,
    monitor: Monitor,
    fields: Vec<(String, Field)>,
    helpers: HashSet<u32>,
}

impl Section<'_, '_, '_> {
    /// Whether everything in the block stays within the class's own state in memory.
    fn stays_within(&mut self, block: u32) -> bool {
        let machine = self.machine;
        std::iter::once(block)
            .chain(machine.below(block))
            .all(|node| match machine.name(node) {
                "LambdaExpression"
                | "MethodReference"
                | "AnonymousClassDeclaration"
                | "LocalClassStatement"
                | "ConstructorCall"
                | "SynchronizedStatement"
                | "SuperExpression"
                | "ExplicitConstructorInvocation" => false,
                "ThisExpression" => machine.bare_this(node),
                "MethodCall" => self.may_call(node),
                "VariableAccess" | "FieldAccess" => self.may_access(node),
                "InfixExpression" | "AssignmentExpression" => machine.quiet_join(node),
                _ => true,
            })
    }

    fn may_call(&mut self, call: u32) -> bool {
        let machine = self.machine;
        let Some((name, first)) = machine.text_of(call, "MethodName").zip(machine.first_kid(call)) else {
            return false;
        };
        if machine.is_own_call(call) {
            return self.may_run_helper(call);
        }
        let kind = Self::receiver_class(machine, first);
        match machine.name(first) {
            "TypeExpression" => pure(&kind, &name) && machine.quiet_arguments(call, &name),
            "VariableAccess" | "StringLiteral" if kind == "java.lang.String" => {
                &*name == "equals" || machine.quiet_arguments(call, &name)
            }
            "VariableAccess" | "FieldAccess" => {
                let field = machine
                    .text_of(first, "Name")
                    .and_then(|field| machine.own_field(self.body, &field));
                field.is_some_and(|field| matches!(field.kind, Kind::Collection { owned: true, .. }))
                    && COLLECTION_CALLS.contains(&&*name)
                    && machine.quiet_lookup(call, first, &name)
            }
            _ => false,
        }
    }

    fn receiver_class(machine: &Machine, receiver: u32) -> String {
        Machine::class_name(machine.node_type(receiver)).unwrap_or_default()
    }

    /// A call of a private helper of the class, whose body follows the same rule.
    fn may_run_helper(&mut self, call: u32) -> bool {
        let Some(helper) = self.machine.own_helper(call, self.body) else {
            return false;
        };
        if !self.helpers.insert(helper) {
            return true;
        }
        let block = self.machine.kids_named(helper, "Block").first().copied();
        block.is_some_and(|block| self.stays_within(block))
    }

    fn may_access(&mut self, access: u32) -> bool {
        let machine = self.machine;
        let Some((name, unit)) = machine.text_of(access, "Name").zip(machine.nearest_unit(access)) else {
            return false;
        };
        let own = machine.on_own_object(access, unit, &name);
        let Some(field) = machine.own_field(self.body, &name) else {
            return machine.name(access) == "VariableAccess" && !own;
        };
        if !own || field.is_constant() {
            return own;
        }
        let escapes = field.kind != Kind::Scalar && machine.use_of(access) == Use::Escape;
        if !field.guardable() || escapes || (field.is_static && !machine.static_monitor(self.monitor)) {
            return false;
        }
        self.fields.push((name.to_string(), field));
        true
    }
}

/// Whether a static call only computes a value.
fn pure(class: &str, method: &str) -> bool {
    PURE.iter()
        .any(|(owner, names)| class == *owner && (names.is_empty() || names.contains(&method)))
}

impl Machine<'_, '_> {
    /// The section only touches the class's own state in memory, guarded by `monitor` everywhere in the class.
    pub fn guards_memory(&self, node: u32, block: u32, monitor: Monitor) -> bool {
        let unit = if self.name(node) == "MethodDeclaration" {
            Some(node)
        } else {
            self.nearest_unit(node)
        };
        let Some((_, body)) = unit.and_then(|unit| self.body_of(unit)) else {
            return false;
        };
        let mut section = Section {
            machine: self,
            body,
            monitor,
            fields: Vec::new(),
            helpers: HashSet::new(),
        };
        let mut guard = Guard::new(self, body, monitor);
        section.stays_within(block) && section.fields.iter().all(|(name, field)| guard.guards(name, *field))
    }

    /// The private method of the class a call on the object itself runs, by its resolved signature.
    fn own_helper(&self, call: u32, body: u32) -> Option<u32> {
        let facts = self.call_facts(call)?;
        if self.elsewhere(call, body) {
            return None;
        }
        let mut found = self.kids_named(body, "MethodDeclaration").into_iter().filter(|method| {
            self.text_of(*method, "Name").as_deref() == Some(facts.name.as_str())
                && self.text_of(*method, "Visibility").as_deref() == Some("private")
                && self.takes(*method, &facts.formals)
        });
        found.next().filter(|_| found.next().is_none())
    }

    /// Whether the method's parameters have these types, type arguments aside.
    fn takes(&self, method: u32, formals: &[Type]) -> bool {
        let lists = self.kids_named(method, "FormalParameters").into_iter();
        let parameters: Vec<u32> = lists
            .flat_map(|list| self.kids_named(list, "FormalParameter"))
            .collect();
        let same = |(parameter, formal): (&u32, &Type)| {
            let kind = self.node_type(*parameter);
            kind.is_some_and(|kind| kind.erased().name() == formal.erased().name())
        };
        parameters.len() == formals.len() && parameters.iter().zip(formals).all(same)
    }

    /// A call on the object itself that resolves to a method another class declares.
    fn elsewhere(&self, call: u32, body: u32) -> bool {
        self.call_facts(call).is_some_and(|facts| {
            Some(facts.qualifier.erased().name()) != Self::class_name(self.node_type(self.parent(body)))
        })
    }
}
