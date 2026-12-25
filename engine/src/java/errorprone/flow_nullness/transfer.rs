//! The transfer rules of `NullnessPropagationTransfer`: the value of each step and what it teaches about access paths.
use super::super::Context;
use super::paths::{self, Name};
use super::{Nullness, Value, calls, places};
use crate::engine::source::named_children;
use crate::java::flow::cfg::{Cfg, unwrap};
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use std::collections::HashMap;
use tree_sitter::Node;

pub type Store = Vec<Option<Value>>;

const NULLABLE: Value = Value {
    nullness: Nullness::Nullable,
    unsure: false,
};
const NONNULL: Value = Value {
    nullness: Nullness::NonNull,
    unsure: false,
};

pub struct Flow<'a, 't> {
    pub context: &'a Context<'a>,
    pub cfg: Cfg<'t>,
    paths: HashMap<String, usize>,
    pub values: HashMap<(usize, usize), Value>,
    pub copy: usize,
    /// A path the engine could not name was written: nothing read afterwards is sure.
    pub lost: bool,
    /// The stores a test leaves when it holds and when it does not, for the step that ends a block with a branch.
    pub split: Option<(Store, Store)>,
    /// The last step and what it gave before unboxing or turning into text: parentheses and a postfix `++` report that.
    pub before: Option<(usize, Value)>,
    /// The handlers some modelled step throws into, which Error Prone surely reaches.
    pub exact: std::collections::HashSet<usize>,
}

pub fn read(store: &Store, path: usize) -> Option<Value> {
    store.get(path).copied().flatten()
}

/// The path that marks a store reached through steps the engine does not model one by one: what it does not hold is
/// unsure there, not the default.
pub const DOUBT: usize = 0;

/// The path that marks a store on a path Error Prone may not have at all (a handler only the unmodelled steps reach):
/// nothing worked out there is sure.
pub const POISON: usize = 1;

/// What a store holds for a path it was never told about: nothing, or an unsure value where the store is in doubt.
fn unknown(store: &Store) -> Option<Value> {
    read(store, DOUBT).map(|_| Value::unsure(Nullness::Nullable))
}

pub fn poisoned(store: &Store) -> bool {
    read(store, POISON).is_some()
}

/// The store with every value unsure and in doubt, and poisoned when Error Prone may not reach where it goes.
pub fn doubted(store: &Store, poison: bool) -> Store {
    let mut doubted: Store = store.iter().map(|slot| slot.map(|value| value.tainted(true))).collect();
    write(&mut doubted, DOUBT, Value::unsure(Nullness::Nullable));
    if poison {
        write(&mut doubted, POISON, Value::unsure(Nullness::Nullable));
    }
    doubted
}

fn write(store: &mut Store, path: usize, value: Value) {
    if store.len() <= path {
        store.resize(path + 1, None);
    }
    store[path] = Some(value);
}

/// Keeps what both stores know, joined. Says whether the target changed.
pub fn join(target: &mut Option<Store>, from: &Store) -> bool {
    let Some(known) = target else {
        *target = Some(from.clone());
        return true;
    };
    let mut changed = false;
    let (doubt, doubted) = (unknown(known), unknown(from));
    for flag in [DOUBT, POISON] {
        if read(from, flag).is_some() && read(known, flag).is_none() {
            write(known, flag, Value::unsure(Nullness::Nullable));
            changed = true;
        }
    }
    for (path, slot) in known.iter_mut().enumerate() {
        let joined = match (*slot, read(from, path)) {
            _ if path == DOUBT || path == POISON => *slot,
            (Some(a), Some(b)) => Some(a.lub(b)),
            (Some(a), None) => doubted.map(|b| a.lub(b)),
            (None, Some(b)) => doubt.map(|a| a.lub(b)),
            (None, None) => None,
        };
        if joined != *slot {
            *slot = joined;
            changed = true;
        }
    }
    changed
}

fn primitive(context: &Context, node: Node) -> bool {
    matches!(context.resolver.type_of(node), Some(Type::Primitive(_)))
}

impl<'a, 't> Flow<'a, 't> {
    pub fn new(context: &'a Context<'a>, cfg: Cfg<'t>) -> Self {
        Flow {
            context,
            cfg,
            paths: HashMap::from([(String::new(), DOUBT), ("\u{1}".to_string(), POISON)]),
            values: HashMap::new(),
            copy: 0,
            lost: false,
            split: None,
            before: None,
            exact: std::collections::HashSet::new(),
        }
    }
    pub fn lose(&mut self, why: &str) {
        if crate::engine::settings::debugging("nullness-lost") {
            eprintln!("LOST {why} in {}", self.context.file.path);
        }
        self.lost = true;
    }
    pub fn path(&mut self, name: String) -> usize {
        let next = self.paths.len();
        *self.paths.entry(name).or_insert(next)
    }
    pub fn set(&mut self, store: &mut Store, name: String, value: Value) {
        let path = self.path(name);
        let poison = poisoned(store);
        write(store, path, value.tainted(poison));
    }
    /// `setNonnullIfTrackable`: a local variable or a field read is known non-null afterwards.
    pub fn non_null(&mut self, store: &mut Store, node: Node, unsure: bool) {
        let node = unwrap(node);
        if !matches!(node.kind(), "identifier" | "field_access") {
            return;
        }
        match paths::trackable(self.context, node) {
            Ok(Some(name)) => self.set(store, name, NONNULL.tainted(unsure)),
            Ok(None) => {}
            Err(()) => self.lose("transfer:1"),
        }
    }
    /// The engine cannot tell what the step does to the variable it reads: what the variable holds afterwards is unsure.
    pub fn doubt(&mut self, store: &mut Store, node: Node, value: Value) {
        let node = unwrap(node);
        if !matches!(node.kind(), "identifier" | "field_access") {
            return;
        }
        match paths::trackable(self.context, node) {
            Ok(Some(name)) => self.set(store, name, value.tainted(true)),
            Ok(None) => {}
            Err(()) => self.lose("transfer:2"),
        }
    }
    pub fn value(&self, node: Node) -> Value {
        self.values
            .get(&(node.id(), self.copy))
            .copied()
            .unwrap_or(Value::unsure(Nullness::Nullable))
    }

    fn local(&mut self, store: &Store, node: Node, id: usize) -> Value {
        if primitive(self.context, node) || super::run::constant_local(self.context, node) {
            return NONNULL;
        }
        let path = self.path(paths::local(id));
        read(store, path).or_else(|| unknown(store)).unwrap_or(NULLABLE)
    }

    /// `fieldNullness`: what a field read gives, from its kind, its initializer in this file, the store, its annotations.
    fn field(&mut self, store: &Store, node: Node, class: &ClassInfo, field: &Field) -> Value {
        let enum_constant = field.flags & flag::ENUM != 0;
        if enum_constant || matches!(field.kind, Type::Primitive(_)) || field.constant.is_some() && field.strict {
            return NONNULL;
        }
        let fixed = field.flags & flag::STATIC != 0 && field.flags & flag::FINAL != 0;
        let constants = [
            "java.math.BigInteger",
            "java.math.BigDecimal",
            "com.google.common.primitives.UnsignedInteger",
            "com.google.common.primitives.UnsignedLong",
            "java.nio.charset.StandardCharsets",
        ];
        if fixed && constants.contains(&class.name.as_str()) {
            return NONNULL;
        }
        if fixed {
            if let Some(value) = super::run::initializer_value(self.context, class, field) {
                return value;
            }
        }
        let found = match paths::trackable(self.context, node) {
            Ok(Some(name)) => {
                let path = self.path(name);
                read(store, path).filter(|value| value.nullness != Nullness::Bottom)
            }
            Ok(None) => None,
            Err(()) => return Value::unsure(Nullness::Nullable),
        };
        if let Some(value) = found.or_else(|| unknown(store)) {
            return value;
        }
        if let Some(declared) = calls::from_names(field.annotations.iter().map(String::as_str)) {
            return Value::sure(declared);
        }
        let variable = matches!(field.generic, Type::Variable(_));
        NULLABLE.tainted(variable && class.flags & flag::SOURCE == 0)
    }

    fn identifier(&mut self, store: &Store, node: Node) -> Value {
        match paths::name(self.context, node) {
            Name::Local(id) => self.local(store, node, id),
            Name::Field(class, field) => self.field(store, node, class, field),
            Name::Unknown => Value::unsure(Nullness::Nullable),
        }
    }

    fn field_access(&mut self, store: &mut Store, node: Node) -> Value {
        let Some(object) = node.child_by_field_name("object") else {
            return Value::unsure(Nullness::Nullable);
        };
        let name = node
            .child_by_field_name("field")
            .map(|field| self.context.text(field))
            .unwrap_or_default();
        if name == "length" && matches!(self.context.resolver.type_of(object), Some(Type::Array(_))) {
            self.non_null(store, object, false);
            return NONNULL;
        }
        let Some((class, field, fixed)) = places::field_of(self.context, node) else {
            self.non_null(store, object, true);
            return Value::unsure(Nullness::Nullable);
        };
        let before = store.clone();
        let value = self.field(&before, node, class, field);
        if !fixed && field.flags & flag::STATIC == 0 {
            self.non_null(store, object, false);
        }
        value
    }

    fn assignment(&mut self, store: &mut Store, node: Node) -> Value {
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
            return Value::unsure(Nullness::Nullable);
        };
        let plain = node
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "=");
        let value = if plain { self.converted(right) } else { NONNULL };
        let left = unwrap(left);
        match left.kind() {
            "identifier" => match paths::trackable(self.context, left) {
                Ok(Some(name)) => self.set(store, name, value),
                Ok(None) => {}
                Err(()) => self.lose("transfer:2"),
            },
            "field_access" => {
                let fixed = places::field_fixed(self.context, left);
                if let (false, Some(object)) = (fixed, left.child_by_field_name("object")) {
                    self.non_null(store, object, places::field_of(self.context, left).is_none());
                }
                match paths::field(self.context, left) {
                    Ok(Some(name)) => self.set(store, name, value),
                    Ok(None) => {}
                    Err(()) => self.lose("transfer:3"),
                }
            }
            "array_access" => {
                if let Some(array) = left.child_by_field_name("array") {
                    self.non_null(store, array, false);
                }
            }
            _ => self.lose("transfer:4"),
        }
        value
    }

    /// The value a write stores: a primitive put in a reference is boxed by `valueOf`, which is never null.
    fn converted(&self, value: Node) -> Value {
        let own = self.value(value);
        if unwrap(value).kind() == "switch_expression" && primitive(self.context, value) {
            NONNULL.tainted(own.unsure)
        } else {
            own
        }
    }

    /// The value of one step; `tested` says the step is the test a branch follows.
    pub fn step(&mut self, node: Node<'t>, store: &mut Store, tested: bool) -> Value {
        let context = self.context;
        match node.kind() {
            "null_literal" => Value::sure(Nullness::Null),
            "identifier" => self.identifier(store, node),
            "field_access" => self.field_access(store, node),
            "method_invocation" => self.call(node, store, tested),
            "assignment_expression" => self.assignment(store, node),
            "update_expression" => {
                let postfix = node.child(0).is_some_and(|first| first.is_named());
                let held = node
                    .named_child(0)
                    .and_then(|target| self.before.filter(|(id, _)| *id == target.id()))
                    .map(|(_, value)| value);
                if let Some(target) = node.named_child(0) {
                    if !primitive(context, target) {
                        match paths::trackable(context, target) {
                            Ok(Some(name)) => self.set(store, name, NONNULL),
                            Ok(None) => {}
                            Err(()) => self.lose("transfer:5"),
                        }
                    }
                }
                match held {
                    Some(value) if postfix => value,
                    _ => NONNULL,
                }
            }
            "variable_declarator" | "resource" => {
                let Some(value) = node.child_by_field_name("value") else {
                    return NONNULL;
                };
                let value = self.converted(value);
                self.set(store, paths::local(node.id()), value);
                value
            }
            "catch_formal_parameter" => {
                self.set(store, paths::local(node.id()), NONNULL);
                NONNULL
            }
            "enhanced_for_statement" => {
                let primitive_kind =
                    |kind: Node| matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type");
                let boxed_from = node
                    .child_by_field_name("value")
                    .and_then(|value| context.resolver.type_of(value))
                    .is_some_and(|kind| matches!(kind, Type::Array(element) if matches!(*element, Type::Primitive(_))));
                let element = node.child_by_field_name("type").is_some_and(primitive_kind) || boxed_from;
                self.set(store, paths::local(node.id()), if element { NONNULL } else { NULLABLE });
                NONNULL
            }
            "binary_expression"
                if node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| matches!(operator.kind(), "==" | "!=")) =>
            {
                let (holds, fails) = self.compared(node, store);
                self.settle(store, holds, fails, tested);
                NONNULL
            }
            "instanceof_expression" => {
                let mut holds = store.clone();
                if let Some(left) = node.child_by_field_name("left") {
                    self.non_null(&mut holds, left, false);
                }
                let fails = store.clone();
                self.settle(store, holds, fails, tested);
                NONNULL
            }
            "parenthesized_expression" => {
                let inner = named_children(node)
                    .into_iter()
                    .find(|inner| !inner.kind().ends_with("comment"));
                let held = inner
                    .and_then(|inner| self.before.filter(|(id, _)| *id == inner.id()))
                    .map(|(_, value)| value);
                held.or_else(|| inner.map(|inner| self.value(inner)))
                    .unwrap_or(NULLABLE)
            }
            "cast_expression" => {
                let written = node.child_by_field_name("type");
                if let Some(declared) = calls::from_names(calls::cast_names(context.file, node)) {
                    return Value::sure(declared);
                }
                let primitive_type = written.is_some_and(|kind| {
                    matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type")
                });
                match node.child_by_field_name("value") {
                    Some(value) if !primitive_type => self.value(value),
                    _ => NONNULL,
                }
            }
            "ternary_expression" => {
                let arms = [
                    node.child_by_field_name("consequence"),
                    node.child_by_field_name("alternative"),
                ];
                let known: Vec<Value> = arms
                    .into_iter()
                    .flatten()
                    .filter_map(|arm| self.values.get(&(arm.id(), self.copy)).copied())
                    .collect();
                let mut typed = places::conditional_primitive(context, node).is_some();
                if places::boolean_conditional(context, node) {
                    match places::reference_target(context, node) {
                        Some(true) => return NONNULL,
                        Some(false) => {}
                        None => typed = false,
                    }
                }
                if known.len() == 2 {
                    known[0].lub(known[1]).tainted(!typed)
                } else {
                    Value::unsure(Nullness::Nullable)
                }
            }
            "switch_expression" => NULLABLE.tainted(primitive(context, node)),
            "array_access" => {
                if let Some(array) = node.child_by_field_name("array") {
                    self.non_null(store, array, false);
                }
                if primitive(context, node) { NONNULL } else { NULLABLE }
            }
            _ => NONNULL,
        }
    }

    /// `handleEqualityComparison`: both sides meet where they are equal; where they are not, a side compared with
    /// null is non-null. A boxed side compared with a primitive is unboxed first and is no path then.
    fn compared(&mut self, node: Node, store: &Store) -> (Store, Store) {
        let (mut equal, mut unequal) = (store.clone(), store.clone());
        let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right")) else {
            return (equal, unequal);
        };
        let (left_value, right_value) = (self.value(left), self.value(right));
        let met = left_value.nullness.glb(right_value.nullness);
        let unsure = left_value.unsure || right_value.unsure;
        for (side, other, own, opposite) in [
            (left, right, left_value, right_value),
            (right, left, right_value, left_value),
        ] {
            if places::unboxed_place(self.context, side) && primitive(self.context, other) {
                continue;
            }
            match paths::trackable(self.context, side) {
                Ok(Some(name)) => {
                    self.set(&mut equal, name.clone(), Value { nullness: met, unsure });
                    self.set(
                        &mut unequal,
                        name,
                        Value {
                            nullness: own.nullness.glb(opposite.nullness.unequal()),
                            unsure,
                        },
                    );
                }
                Ok(None) => {}
                Err(()) => self.lose("transfer:9"),
            }
        }
        if node
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "!=")
        {
            (unequal, equal)
        } else {
            (equal, unequal)
        }
    }

    /// A conditional step: a branch takes the two stores apart, any other place joins them again.
    pub fn settle(&mut self, store: &mut Store, holds: Store, fails: Store, tested: bool) {
        if tested {
            self.split = Some((holds, fails));
            return;
        }
        let mut joined = Some(holds);
        join(&mut joined, &fails);
        if let Some(joined) = joined {
            *store = joined;
        }
    }

    /// Whether a step's value is unboxed where it is used: it is non-null afterwards, and so is what it reads.
    pub fn unboxed(&self, node: Node, tested: bool) -> bool {
        places::unboxed_place(self.context, node)
            || tested && places::condition(node) && places::boxed(self.context, node)
    }

    /// Whether the engine cannot tell if the step's value is unboxed where it is used.
    pub fn unboxed_unsure(&self, node: Node) -> bool {
        places::unboxed_unsure(self.context, node)
    }
}
