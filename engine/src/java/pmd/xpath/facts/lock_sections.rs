//! The two shapes of `nitpicker:inMemoryLock()` (`locks.rs`): what a guarded section may do, and whether the class
//! guards each field the section touches the same way everywhere.
mod quiet_values;

use super::super::eval::Machine;
use super::Use;
use super::locks::{Field, Held, Kind, Monitor};
use crate::java::pmd::tree::ROOT;
use std::collections::{BTreeSet, HashSet};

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
struct Walk {
    fields: Vec<(String, Field)>,
    helpers: HashSet<u32>,
}

impl<'a, 't> Machine<'a, 't> {
    /// The section only touches the class's own state in memory, guarded by `monitor` everywhere in the class.
    pub(super) fn guards_memory(&self, section: u32, block: u32, monitor: Monitor) -> bool {
        let Some((_, body)) = self.nearest_unit_or_self(section).and_then(|unit| self.body_of(unit)) else {
            return false;
        };
        let mut walk = Walk {
            fields: Vec::new(),
            helpers: HashSet::new(),
        };
        if !self.walk_section(block, body, monitor, &mut walk) {
            return false;
        }
        walk.fields
            .iter()
            .all(|(name, field)| self.guarded_everywhere(body, name, *field, monitor))
    }

    fn nearest_unit_or_self(&self, node: u32) -> Option<u32> {
        if self.name(node) == "MethodDeclaration" {
            Some(node)
        } else {
            self.nearest_unit(node)
        }
    }

    fn walk_section(&self, block: u32, body: u32, monitor: Monitor, walk: &mut Walk) -> bool {
        for node in std::iter::once(block).chain(self.below(block)) {
            let fine = match self.name(node) {
                "LambdaExpression"
                | "MethodReference"
                | "AnonymousClassDeclaration"
                | "LocalClassStatement"
                | "ConstructorCall"
                | "SynchronizedStatement"
                | "SuperExpression"
                | "ExplicitConstructorInvocation" => false,
                "ThisExpression" => self.bare_this(node),
                "MethodCall" => self.call_in_section(node, body, monitor, walk),
                "VariableAccess" | "FieldAccess" => self.access_in_section(node, body, monitor, walk),
                "InfixExpression" | "AssignmentExpression" => self.quiet_join(node),
                _ => true,
            };
            if !fine {
                return false;
            }
        }
        true
    }

    fn call_in_section(&self, call: u32, body: u32, monitor: Monitor, walk: &mut Walk) -> bool {
        let Some(name) = self.text_of(call, "MethodName") else {
            return false;
        };
        let Some(first) = self.first_kid(call) else {
            return false;
        };
        if self.name(first) == "ArgumentList" || self.bare_this(first) {
            let Some(helper) = self.own_helper(call, body) else {
                return false;
            };
            if !walk.helpers.insert(helper) {
                return true;
            }
            return self
                .kids_named(helper, "Block")
                .first()
                .is_some_and(|inner| self.walk_section(*inner, body, monitor, walk));
        }
        let kind = self.class_name(self.node_type(first));
        if self.name(first) == "TypeExpression" {
            return PURE.iter().any(|(owner, names)| {
                kind.as_deref() == Some(*owner) && (names.is_empty() || names.contains(&&*name))
            }) && self.quiet_arguments(call, &name);
        }
        if kind.as_deref() == Some("java.lang.String") && matches!(self.name(first), "VariableAccess" | "StringLiteral")
        {
            return &*name == "equals" || self.quiet_arguments(call, &name);
        }
        let own = matches!(self.name(first), "VariableAccess" | "FieldAccess")
            && self
                .text_of(first, "Name")
                .and_then(|field| self.own_field(body, &field))
                .is_some_and(|field| matches!(field.kind, Kind::Collection { owned: true, .. }));
        own && COLLECTION_CALLS.contains(&&*name) && self.quiet_lookup(call, first, &name)
    }

    /// The private method of the class a call on the object itself runs, by its resolved signature.
    pub(super) fn own_helper(&self, call: u32, body: u32) -> Option<u32> {
        let facts = self.call_facts(call)?;
        let owner = self.parent(body);
        if Some(facts.qualifier.erased().name()) != self.class_name(self.node_type(owner)) {
            return None;
        }
        let found: Vec<u32> = self
            .kids_named(body, "MethodDeclaration")
            .into_iter()
            .filter(|method| self.text_of(*method, "Name").as_deref() == Some(facts.name.as_str()))
            .filter(|method| self.text_of(*method, "Visibility").as_deref() == Some("private"))
            .filter(|method| {
                let parameters: Vec<u32> = self
                    .kids_named(*method, "FormalParameters")
                    .into_iter()
                    .flat_map(|list| self.kids_named(list, "FormalParameter"))
                    .collect();
                parameters.len() == facts.formals.len()
                    && parameters.iter().zip(&facts.formals).all(|(parameter, formal)| {
                        self.node_type(*parameter)
                            .is_some_and(|kind| kind.erased().name() == formal.erased().name())
                    })
            })
            .collect();
        match found.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// A call on the object itself that resolves to a method another class declares.
    fn elsewhere(&self, call: u32, body: u32) -> bool {
        self.call_facts(call).is_some_and(|facts| {
            Some(facts.qualifier.erased().name()) != self.class_name(self.node_type(self.parent(body)))
        })
    }

    fn access_in_section(&self, access: u32, body: u32, monitor: Monitor, walk: &mut Walk) -> bool {
        let Some(name) = self.text_of(access, "Name") else {
            return false;
        };
        let Some(unit) = self.nearest_unit(access) else {
            return false;
        };
        let field = self.own_field(body, &name);
        let on_this = match self.name(access) {
            "VariableAccess" => true,
            _ => self.first_kid(access).is_some_and(|receiver| self.bare_this(receiver)),
        };
        let Some(field) = field else {
            return self.name(access) == "VariableAccess" && self.hides(unit, &name);
        };
        if !on_this || (self.name(access) == "VariableAccess" && self.hides(unit, &name)) {
            return false;
        }
        if field.final_ && field.kind == Kind::Scalar {
            return true;
        }
        let escapes = self.use_of(access) == Use::Escape && field.kind != Kind::Scalar;
        let fits = match field.kind {
            Kind::Scalar => true,
            Kind::Collection { owned, .. } => owned,
            Kind::Other => false,
        };
        if !field.private || !fits || escapes || (field.is_static && !self.static_monitor(monitor)) {
            return false;
        }
        walk.fields.push((name.to_string(), field));
        true
    }

    /// Every use of the field in the class outside its construction runs under `monitor`; a concurrent collection
    /// may also be read without it. No use hands a collection out.
    fn guarded_everywhere(&self, body: u32, name: &str, field: Field, monitor: Monitor) -> bool {
        for access in self.below(body) {
            if !matches!(self.name(access), "VariableAccess" | "FieldAccess")
                || self.text_of(access, "Name").as_deref() != Some(name)
            {
                continue;
            }
            let up = self.parent(access);
            if up != ROOT && self.name(up) == "SynchronizedStatement" && self.first_kid(up) == Some(access) {
                continue;
            }
            let Some(unit) = self.nearest_unit(access) else {
                return false;
            };
            if self.parent(unit) == body && self.constructs(unit, field.is_static) && !self.deferred(access, unit) {
                continue;
            }
            let on_this = self.name(access) == "VariableAccess"
                || self.first_kid(access).is_some_and(|receiver| self.bare_this(receiver));
            if !on_this || (self.name(access) == "VariableAccess" && self.hides(unit, name)) {
                return false;
            }
            let effect = self.use_of(access);
            if effect == Use::Escape && field.kind != Kind::Scalar {
                return false;
            }
            let read_freely = matches!(field.kind, Kind::Collection { concurrent: true, .. }) && effect == Use::Read;
            if !read_freely
                && !self
                    .held_at(access, body, field.is_static, &mut BTreeSet::new())
                    .holds(monitor)
            {
                return false;
            }
        }
        true
    }

    /// Code that builds the object (or the class, for a static field) before anyone else can see it.
    fn constructs(&self, unit: u32, is_static: bool) -> bool {
        match self.name(unit) {
            "ConstructorDeclaration" => !is_static,
            "Initializer" | "FieldDeclaration" => self.flag_of(unit, "Static") == is_static,
            _ => false,
        }
    }

    /// The monitors certainly held where a node runs: those around it in its unit, and for a private helper those
    /// every caller of it holds.
    fn held_at(&self, node: u32, body: u32, is_static: bool, visiting: &mut BTreeSet<u32>) -> Held {
        let Some((unit, monitors)) = self.held_around(node) else {
            return Held::Under(BTreeSet::new());
        };
        let around = Held::Under(monitors.clone());
        if self.name(unit) != "MethodDeclaration"
            || self.text_of(unit, "Visibility").as_deref() != Some("private")
            || self.parent(unit) != body
        {
            return around;
        }
        if !visiting.insert(unit) {
            return Held::Under(BTreeSet::new());
        }
        let callers = self.helper_callers(unit, body, is_static, visiting);
        visiting.remove(&unit);
        match callers {
            Held::Never => Held::Never,
            Held::Under(inherited) => Held::Under(monitors.union(&inherited).copied().collect()),
        }
    }

    fn helper_callers(&self, helper: u32, body: u32, is_static: bool, visiting: &mut BTreeSet<u32>) -> Held {
        let Some(name) = self.text_of(helper, "Name") else {
            return Held::Under(BTreeSet::new());
        };
        let mut held = Held::Never;
        let mut scope = self.parent(body);
        while scope != ROOT && self.parent(scope) != ROOT {
            scope = self.parent(scope);
        }
        for call in self.below(scope) {
            let kind = self.name(call);
            if !matches!(kind, "MethodCall" | "MethodReference")
                || self.text_of(call, "MethodName").as_deref() != Some(&*name)
            {
                continue;
            }
            let own = kind == "MethodCall"
                && self
                    .first_kid(call)
                    .is_some_and(|first| self.name(first) == "ArgumentList" || self.bare_this(first));
            let reaches = self.own_helper(call, body);
            if own && ((reaches.is_some() && reaches != Some(helper)) || self.elsewhere(call, body)) {
                continue;
            }
            let at = if !own || reaches.is_none() {
                Held::Under(BTreeSet::new())
            } else if self.nearest_unit(call).is_some_and(|unit| {
                self.constructs(unit, is_static) && self.parent(unit) == body && !self.deferred(call, unit)
            }) {
                Held::Never
            } else {
                self.held_at(call, body, is_static, visiting)
            };
            held = held.meet(at);
        }
        held
    }

    /// The double-checked lazy initialisation of a private `volatile` field (`locks.rs`).
    pub(super) fn lazy_init(&self, statement: u32, block: u32, monitor: Monitor) -> bool {
        let outer = self.parent(statement);
        let around = if outer == ROOT { ROOT } else { self.parent(outer) };
        if outer == ROOT
            || self.name(outer) != "Block"
            || self.tree.nodes[outer as usize].children.len() != 1
            || around == ROOT
        {
            return false;
        }
        let Some(name) = self.null_check(around, outer) else {
            return false;
        };
        let inner = match self.tree.nodes[block as usize].children.as_slice() {
            [only] => *only,
            _ => return false,
        };
        if self.null_check(inner, ROOT).as_deref() != Some(&*name) {
            return false;
        }
        let then = self.tree.nodes[inner as usize].children[1];
        let statement_of = match self.name(then) {
            "Block" => match self.tree.nodes[then as usize].children.as_slice() {
                [only] => *only,
                _ => return false,
            },
            _ => then,
        };
        let assignment = self
            .first_kid(statement_of)
            .filter(|_| self.name(statement_of) == "ExpressionStatement");
        let Some(assignment) = assignment.filter(|node| {
            self.name(*node) == "AssignmentExpression" && self.text_of(*node, "Operator").as_deref() == Some("=")
        }) else {
            return false;
        };
        let Some(target) = self
            .first_kid(assignment)
            .filter(|target| self.names_own(*target, &name))
        else {
            return false;
        };
        let Some((_, body)) = self.nearest_unit(statement).and_then(|unit| self.body_of(unit)) else {
            return false;
        };
        let Some(field) = self.own_field(body, &name) else {
            return false;
        };
        if !field.private || !field.volatile || field.final_ || field.is_static != self.static_monitor(monitor) {
            return false;
        }
        self.below(body)
            .filter(|access| *access != target && matches!(self.name(*access), "VariableAccess" | "FieldAccess"))
            .all(|access| {
                self.text_of(access, "Name").as_deref() != Some(&*name)
                    || !matches!(self.use_of(access), Use::Write | Use::Change)
                    || self
                        .nearest_unit(access)
                        .is_some_and(|unit| self.parent(unit) == body && self.constructs(unit, field.is_static))
            })
    }

    /// The field an `if` with no `else` tests for `null` (`f == null`), with `then` as its block when given.
    fn null_check(&self, statement: u32, then: u32) -> Option<std::sync::Arc<str>> {
        let kids = &self.tree.nodes[statement as usize].children;
        if self.name(statement) != "IfStatement" || kids.len() != 2 || (then != ROOT && kids[1] != then) {
            return None;
        }
        let test = kids[0];
        if self.name(test) != "InfixExpression" || self.text_of(test, "Operator").as_deref() != Some("==") {
            return None;
        }
        let sides = &self.tree.nodes[test as usize].children;
        let access = match sides.as_slice() {
            [left, right] if self.name(*right) == "NullLiteral" => *left,
            [left, right] if self.name(*left) == "NullLiteral" => *right,
            _ => return None,
        };
        let name = self.text_of(access, "Name")?;
        self.names_own(access, &name).then_some(name)
    }

    /// The node names the field `name` of the object itself: `this.name`, or a bare name no local hides.
    fn names_own(&self, access: u32, name: &str) -> bool {
        match self.name(access) {
            "VariableAccess" => {
                self.text_of(access, "Name").as_deref() == Some(name)
                    && self.nearest_unit(access).is_some_and(|unit| !self.hides(unit, name))
            }
            "FieldAccess" => {
                self.text_of(access, "Name").as_deref() == Some(name)
                    && self.first_kid(access).is_some_and(|receiver| self.bare_this(receiver))
            }
            _ => false,
        }
    }
}
