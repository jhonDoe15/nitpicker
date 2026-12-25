//! NullAway's dereference check on the engine's own control-flow graph: which expressions may be null where
//! they are dereferenced. Follows NullAway 0.14.2 (MIT licence, Copyright (c) 2017 Uber Technologies, Inc.):
//! facts are kept per access path (a local, a field chain, a call without arguments), joined where paths meet.
use super::Context;
use crate::engine::nodes::java_kinds::Tag;
mod contracts;
mod fields;
mod functional;
pub(super) mod locations;
mod locations_fix;
mod map_fills;
pub(super) mod marking;
mod models;
mod partitions;
mod sites;
mod streams;
use crate::engine::source::{children, named_children, parent, walk};
use crate::java::flow::cfg::{self, Cfg, Exit, Guard, unwrap};
use crate::java::types::expr::{Binding, Call, Receiver};
use crate::java::types::model::{ClassInfo, Field, Type, flag};
use std::collections::{HashMap, VecDeque};
use tree_sitter::Node;

const ABSENT: u8 = 0;
const NULL: u8 = 1;
const NONNULL: u8 = 2;
const NULLABLE: u8 = 3;
const BOTTOM: u8 = 4;

fn least_upper(a: u8, b: u8) -> u8 {
    if a == b || b == BOTTOM {
        a
    } else if a == BOTTOM {
        b
    } else {
        NULLABLE
    }
}

fn greatest_lower(a: u8, b: u8) -> u8 {
    if a == b || b == NULLABLE {
        a
    } else if a == NULLABLE {
        b
    } else {
        BOTTOM
    }
}

type Store = Vec<u8>;

/// What was already reported: a node and the kind of finding, since one node can carry two kinds.
type Seen = std::collections::HashSet<(usize, u8)>;
const DEREFERENCED: u8 = 0;
const PASSED: u8 = 1;
const RETURNED: u8 = 2;
const STORED: u8 = 3;
const UNBOXED: u8 = 4;
const SELECTED: u8 = 5;
const LOOPED: u8 = 6;

fn read(store: &Store, path: usize) -> u8 {
    store.get(path).copied().unwrap_or(ABSENT)
}

fn write(store: &mut Store, path: usize, value: u8) {
    if store.len() <= path {
        store.resize(path + 1, ABSENT);
    }
    store[path] = value;
}

/// Keeps what both sides know. Says whether the target changed.
fn join(target: &mut Option<Store>, from: &Store) -> bool {
    let Some(known) = target else {
        *target = Some(from.clone());
        return true;
    };
    let mut changed = false;
    for (path, slot) in known.iter_mut().enumerate() {
        let other = read(from, path);
        let joined = if *slot == ABSENT || other == ABSENT {
            ABSENT
        } else {
            least_upper(*slot, other)
        };
        if joined != *slot {
            *slot = joined;
            changed = true;
        }
    }
    changed
}

fn annotated_packages<'a>(context: &'a Context) -> &'a [String] {
    &context.nullaway_packages
}

/// Whether a debug switch (`resolver` for call resolution, `steps` for step values) names the line of a node,
/// as a list of `File.java:line` path endings.
fn traced(context: &Context, node: Node, switch: &'static str) -> bool {
    static WANTED: std::sync::OnceLock<HashMap<&'static str, Vec<String>>> = std::sync::OnceLock::new();
    let wanted = WANTED.get_or_init(|| {
        let listed = |switch: &'static str| {
            (
                switch,
                crate::engine::settings::debug_value(switch)
                    .map(|list| {
                        list.split(',')
                            .filter(|one| !one.is_empty())
                            .map(String::from)
                            .collect()
                    })
                    .unwrap_or_default(),
            )
        };
        HashMap::from([listed("resolver"), listed("steps")])
    });
    let lines = &wanted[switch];
    !lines.is_empty() && {
        let place = format!("{}:{}", context.file.path, node.start_position().row + 1);
        lines.iter().any(|one| place.ends_with(one.as_str()))
    }
}

fn annotated(context: &Context, class: &str) -> bool {
    let packages = annotated_packages(context);
    let listed = packages.is_empty()
        || packages
            .iter()
            .any(|package| class.starts_with(package.as_str()) && class[package.len()..].starts_with('.'));
    context.resolver.index.null_checked(class, listed)
}

fn strip(mut node: Node) -> Node {
    loop {
        let inner = unwrap(node);
        match inner.tag() {
            "cast_expression" => match inner.child_by_field_name("value") {
                Some(value) => node = value,
                None => return inner,
            },
            _ => return inner,
        }
    }
}

struct Flow<'a, 't> {
    context: &'a Context<'a>,
    cfg: Cfg<'t>,
    paths: HashMap<String, usize>,
    values: HashMap<(usize, usize), u8>,
    /// Which lowering of a `finally` body is being worked on.
    copy: usize,
    /// Names bound inside the body: parameters, declared variables, loop and catch variables.
    locals: std::collections::HashSet<String>,
    /// What is known where a lambda or a class inside a method starts, by node.
    inner: HashMap<usize, Vec<(String, u8)>>,
    /// The switch expression each result node belongs to.
    owners: HashMap<usize, usize>,
}

impl<'a, 't> Flow<'a, 't> {
    fn text(&self, node: Node) -> &'a str {
        self.context.file.text_of(node)
    }
    fn path(&mut self, name: String) -> usize {
        let next = self.paths.len();
        *self.paths.entry(name).or_insert(next)
    }
    fn value(&self, node: Node) -> u8 {
        self.known(node).unwrap_or(NONNULL)
    }
    /// The ternary or switch expression that takes this node's value as its own, so that the value
    /// travels in the store and a later arm reaches the join again.
    fn owner(&self, node: Node) -> Option<usize> {
        if let Some(switch) = self.owners.get(&node.id()) {
            return Some(*switch);
        }
        let parent = parent(node).filter(|parent| parent.kind() == "ternary_expression")?;
        let arm = ["consequence", "alternative"]
            .into_iter()
            .any(|field| parent.child_by_field_name(field) == Some(node));
        arm.then(|| parent.id())
    }
    fn known(&self, node: Node) -> Option<u8> {
        self.values.get(&(node.id(), self.copy)).copied()
    }
    fn local(&mut self, name: Node) -> usize {
        let name = self.text(name).to_string();
        self.locals.insert(name.clone());
        self.path(name)
    }

    /// A record component read as a field from a method of the record: whether it may be null.
    fn component(&self, usage: Node) -> Option<bool> {
        let name = self.text(usage);
        if self.locals.contains(name) {
            return None;
        }
        let mut current = parent(usage);
        while let Some(at) = current {
            match at.kind() {
                "compact_constructor_declaration"
                | "class_declaration"
                | "interface_declaration"
                | "enum_declaration" => return None,
                "record_declaration" => {
                    let parameters = at.child_by_field_name("parameters")?;
                    let found = children(parameters).into_iter().find(|part| {
                        part.child_by_field_name("name")
                            .is_some_and(|written| self.text(written) == name)
                    })?;
                    return Some(crate::java::helpers::marked_nullable(self.context.file, found));
                }
                _ => current = parent(at),
            }
        }
        None
    }

    fn field(&self, access: Node) -> Option<(&'a ClassInfo, &'a Field, bool)> {
        let resolver = self.context.resolver;
        let name = self.text(access.child_by_field_name("field")?);
        match resolver.receiver(access.child_by_field_name("object")?)? {
            Receiver::Static(owner) => resolver
                .index
                .field(&owner, name)
                .map(|(class, field)| (class, field, true)),
            Receiver::Value(Type::Class(owner, _)) => resolver
                .index
                .field(&owner, name)
                .map(|(class, field)| (class, field, false)),
            Receiver::Value(_) => None,
        }
    }

    /// Whether a field access reads a static field or goes through a type name: nothing is dereferenced then.
    fn fixed(&self, access: Node, found: Option<(&ClassInfo, &Field, bool)>) -> bool {
        match found {
            Some((_, field, fixed)) => fixed || field.flags & flag::STATIC != 0,
            None => access
                .child_by_field_name("object")
                .is_none_or(|object| !matches!(self.context.resolver.receiver(object), Some(Receiver::Value(_)))),
        }
    }

    fn nullable_field(&self, class: &ClassInfo, field: &Field) -> bool {
        field.flags & flag::NULLABLE != 0 && annotated(self.context, &class.name)
    }

    /// A value that a path can pass through: `this` and the like, besides real paths.
    fn base(&mut self, node: Node) -> Option<String> {
        let node = strip(node);
        match node.kind() {
            "this" | "super" => Some("this".to_string()),
            // A map read with a variable key ends a path: nothing is known about what is read from its result.
            "method_invocation" if self.variable_map_read(node) => None,
            _ => self.name_of(node),
        }
    }

    /// `z ? boxed : 0`: one arm is a primitive number and the other a number too, so javac unboxes the conditional.
    fn numeric_conditional(&self, expression: Node) -> bool {
        let resolver = self.context.resolver;
        let number = |kind: &Type| match kind {
            Type::Primitive(name) => *name != "boolean",
            Type::Class(name, _) => matches!(
                name.as_str(),
                "java.lang.Integer"
                    | "java.lang.Long"
                    | "java.lang.Short"
                    | "java.lang.Byte"
                    | "java.lang.Character"
                    | "java.lang.Float"
                    | "java.lang.Double"
            ),
            _ => false,
        };
        let arms: Vec<Option<Type>> = ["consequence", "alternative"]
            .into_iter()
            .map(|field| {
                expression
                    .child_by_field_name(field)
                    .and_then(|arm| resolver.type_of(arm))
            })
            .collect();
        let primitive = arms.iter().any(|arm| matches!(arm, Some(Type::Primitive(_))));
        let boolean = arms.iter().flatten().all(|arm| {
            matches!(arm, Type::Primitive("boolean"))
                || matches!(arm, Type::Class(name, _) if name == "java.lang.Boolean")
        });
        primitive && (arms.iter().all(|arm| arm.as_ref().is_some_and(number)) || boolean)
    }

    fn variable_map_read(&self, node: Node) -> bool {
        let given: Vec<Node> = node
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default();
        let read = self
            .context
            .resolver
            .resolve_call(node)
            .is_some_and(|call| map_method(self.context.resolver, &call, "get", 1));
        read && given.first().is_some_and(|key| self.constant(*key).is_none())
    }

    fn constant(&self, node: Node) -> Option<String> {
        let node = unwrap(node);
        let kind = node.kind();
        if kind.ends_with("_literal") && kind != "null_literal" || kind == "true" || kind == "false" {
            return Some(self.text(node).to_string());
        }
        None
    }

    /// What names a map entry: a string or whole-number literal, such a literal boxed by `valueOf`, or a path.
    fn key(&mut self, node: Node) -> Option<String> {
        let plain = unwrap(node);
        match plain.kind() {
            "string_literal"
            | "decimal_integer_literal"
            | "hex_integer_literal"
            | "octal_integer_literal"
            | "binary_integer_literal" => Some(self.text(plain).to_string()),
            "method_invocation"
                if plain
                    .child_by_field_name("name")
                    .is_some_and(|name| self.text(name) == "valueOf") =>
            {
                let boxing = self
                    .context
                    .resolver
                    .resolve_call(plain)
                    .filter(|call| matches!(call.declaring.as_str(), "java.lang.Integer" | "java.lang.Long"));
                let given: Vec<Node> = plain
                    .child_by_field_name("arguments")
                    .map(named_children)
                    .unwrap_or_default();
                match (boxing, given.as_slice()) {
                    (Some(_), [only]) => self.key(*only),
                    _ if matches!(self.context.resolver.resolve_call(plain), Some(call) if call.declaring.starts_with("java.lang.") && call.method.is_static) => {
                        None
                    }
                    _ => self.name_of(node),
                }
            }
            "unary_expression" if self.text(plain).starts_with('-') => {
                let operand = plain.child_by_field_name("operand")?;
                matches!(
                    operand.kind(),
                    "decimal_integer_literal"
                        | "hex_integer_literal"
                        | "octal_integer_literal"
                        | "binary_integer_literal"
                )
                .then(|| self.text(plain).to_string())
            }
            // NullAway follows a boxed key only through `Integer.valueOf` and `Long.valueOf`.
            _ if matches!(self.context.resolver.type_of(plain), Some(Type::Primitive(kind)) if !matches!(kind, "int" | "long")) => {
                None
            }
            // NullAway keys a map read only by a literal, a boxed literal or an access path.
            "identifier" | "field_access" | "method_invocation" => self.name_of(node),
            _ => None,
        }
    }

    fn name_of(&mut self, node: Node) -> Option<String> {
        let node = strip(node);
        let resolver = self.context.resolver;
        match node.kind() {
            "identifier" if resolver.binding(node, self.text(node)).is_none() => resolver
                .pattern_variable(node, self.text(node))
                .map(|_| self.text(node).to_string()),
            "identifier" => match resolver.binding(node, self.text(node))? {
                Binding::Local(_) if self.component(node).is_some() => Some(format!("this.{}", self.text(node))),
                Binding::Local(_) => Some(self.text(node).to_string()),
                Binding::Field(_, class, field) if field.flags & flag::STATIC != 0 => {
                    Some(format!("{}.{}", class.name, field.name))
                }
                Binding::Field(..) => Some(format!("this.{}", self.text(node))),
            },
            "field_access" => {
                let (class, field, fixed) = self.field(node)?;
                if fixed || field.flags & flag::STATIC != 0 {
                    return Some(format!("{}.{}", class.name, field.name));
                }
                let base = self.base(node.child_by_field_name("object")?)?;
                Some(format!("{base}.{}", field.name))
            }
            "method_invocation" => {
                let call = resolver.resolve_call(node)?;
                let arguments: Vec<Node> = node
                    .child_by_field_name("arguments")
                    .map(named_children)
                    .unwrap_or_default();
                let arguments: Vec<Node> = arguments
                    .into_iter()
                    .filter(|argument| !argument.kind().ends_with("comment"))
                    .collect();
                let object = node.child_by_field_name("object");
                if map_method(resolver, &call, "get", 1) {
                    let key = self.key(arguments[0])?;
                    let base = match object {
                        Some(object) => self.base(object)?,
                        None => "this".to_string(),
                    };
                    return Some(format!("{base}.get[{key}]"));
                }
                if map_method(resolver, &call, "remove", 1) {
                    return None;
                }
                let mut constants = Vec::new();
                for argument in &arguments {
                    constants.push(self.constant(*argument)?);
                }
                if call.method.is_static {
                    return Some(format!(
                        "{}.{}({})",
                        call.declaring,
                        call.method.name,
                        constants.join(",")
                    ));
                }
                let base = match object {
                    Some(object) => self.base(object)?,
                    None => "this".to_string(),
                };
                Some(format!("{base}.{}({})", call.method.name, constants.join(",")))
            }
            "array_access" => {
                let array = strip(node.child_by_field_name("array")?);
                let index = node.child_by_field_name("index")?;
                if !matches!(array.kind(), "identifier" | "field_access") {
                    return None;
                }
                let at = if index.kind() == "decimal_integer_literal"
                    || matches!(index.kind(), "identifier" | "field_access")
                {
                    self.text(index).to_string()
                } else {
                    return None;
                };
                let base = self.name_of(array)?;
                Some(format!("{base}[{at}]"))
            }
            _ => None,
        }
    }

    fn path_of(&mut self, node: Node) -> Option<usize> {
        let name = self.name_of(node)?;
        Some(self.path(name))
    }

    fn known_or(&mut self, store: &Store, node: Node, otherwise: u8) -> u8 {
        match self.path_of(node) {
            Some(path) if read(store, path) != ABSENT => read(store, path),
            _ => otherwise,
        }
    }

    fn settle(&mut self, store: &mut Store, node: Node, value: u8) {
        if let Some(path) = self.path_of(node) {
            write(store, path, value);
        }
    }

    fn arguments(call: Node<'t>) -> Vec<Node<'t>> {
        let list: Vec<Node> = call
            .child_by_field_name("arguments")
            .map(named_children)
            .unwrap_or_default();
        list.into_iter()
            .filter(|argument| !argument.kind().ends_with("comment"))
            .collect()
    }

    fn step(&mut self, node: Node<'t>, store: &mut Store) -> u8 {
        let value = self.step_value(node, store);
        // The loop reads the iterable once, before its first test: it is not null after the loop either.
        let iterated = parent(node)
            .filter(|holder| holder.kind() == "enhanced_for_statement")
            .and_then(|holder| holder.child_by_field_name("value"));
        if iterated.is_some_and(|iterated| iterated.id() == node.id()) {
            self.settle(store, node, NONNULL);
        }
        value
    }

    fn step_value(&mut self, node: Node<'t>, store: &mut Store) -> u8 {
        let resolver = self.context.resolver;
        match node.kind() {
            "null_literal" => NULL,
            "identifier" => match resolver.binding(node, self.text(node)) {
                Some(Binding::Local(Some(Type::Primitive(_)))) => NONNULL,
                Some(Binding::Local(_)) => match self.component(node) {
                    Some(true) => self.known_or(store, node, NULLABLE),
                    _ => self.known_or(store, node, NONNULL),
                },
                Some(Binding::Field(_, class, field)) if self.nullable_field(class, field) => {
                    self.known_or(store, node, NULLABLE)
                }
                _ => NONNULL,
            },
            "field_access" => {
                let found = self.field(node);
                let fixed = self.fixed(node, found);
                if let (false, Some(object)) = (fixed, node.child_by_field_name("object")) {
                    self.settle(store, object, NONNULL);
                }
                match found {
                    Some((class, field, _)) if self.nullable_field(class, field) => {
                        self.known_or(store, node, NULLABLE)
                    }
                    _ => NONNULL,
                }
            }
            "method_invocation" => self.call(node, store),
            "assignment_expression" => {
                let (Some(left), Some(right)) = (node.child_by_field_name("left"), node.child_by_field_name("right"))
                else {
                    return NONNULL;
                };
                let plain = node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| operator.kind() == "=");
                let value = if plain { self.value(right) } else { NONNULL };
                match left.kind() {
                    "identifier" => self.settle(store, left, value),
                    "field_access" => {
                        let fixed = self.fixed(left, self.field(left));
                        if let (false, Some(object)) = (fixed, left.child_by_field_name("object")) {
                            self.settle(store, object, NONNULL);
                        }
                        self.settle(store, left, value);
                    }
                    "array_access" => {
                        if let Some(array) = left.child_by_field_name("array") {
                            self.settle(store, array, NONNULL);
                        }
                    }
                    _ => {}
                }
                value
            }
            // A comparison used as a value: both outcomes meet again, and what each side was is then in the store.
            "binary_expression"
                if node
                    .child_by_field_name("operator")
                    .is_some_and(|operator| matches!(operator.kind(), "==" | "!=")) =>
            {
                let sides: Vec<Node> = ["left", "right"]
                    .into_iter()
                    .filter_map(|side| node.child_by_field_name(side))
                    .collect();
                for (at, side) in sides.iter().enumerate() {
                    if sides.len() == 2 && self.boxed(*side) && self.primitive(sides[1 - at]) {
                        continue;
                    }
                    let whole = unwrap(*side);
                    let target = if whole.kind() == "assignment_expression" {
                        whole.child_by_field_name("left").unwrap_or(whole)
                    } else {
                        whole
                    };
                    if let (Some(own), Some(path)) = (self.known(whole), self.path_of(target)) {
                        write(store, path, own);
                    }
                }
                NONNULL
            }
            "variable_declarator" | "resource" => {
                let Some(name) = node.child_by_field_name("name") else {
                    return NONNULL;
                };
                let Some(value) = node.child_by_field_name("value") else {
                    self.local(name);
                    return NONNULL;
                };
                let value = self.value(value);
                let path = self.local(name);
                write(store, path, value);
                value
            }
            "enhanced_for_statement" => {
                if let Some(value) = node.child_by_field_name("value") {
                    self.settle(store, value, NONNULL);
                }
                if let Some(name) = node.child_by_field_name("name") {
                    let path = self.local(name);
                    write(store, path, NONNULL);
                    let keys = node
                        .child_by_field_name("value")
                        .map(strip)
                        .filter(|value| value.kind() == "method_invocation");
                    let map = keys.filter(|keys| {
                        resolver
                            .resolve_call(*keys)
                            .is_some_and(|call| map_method(resolver, &call, "keySet", 0))
                    });
                    if let Some(base) = map
                        .and_then(|keys| keys.child_by_field_name("object"))
                        .and_then(|map| self.base(map))
                    {
                        let path = self.path(format!("{base}.get[{}]", self.text(name)));
                        write(store, path, NONNULL);
                    }
                }
                NONNULL
            }
            "catch_formal_parameter" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let path = self.local(name);
                    write(store, path, NONNULL);
                }
                NONNULL
            }
            "method_reference" => NONNULL,
            "switch_label" => {
                let holds_null = |label: Node| {
                    named_children(label).into_iter().any(|part| {
                        part.kind() == "null_literal"
                            || named_children(part)
                                .into_iter()
                                .any(|inner| inner.kind() == "null_literal")
                    })
                };
                let switch = std::iter::successors(parent(node), |above| parent(*above))
                    .find(|parent| matches!(parent.kind(), "switch_expression" | "switch_statement"));
                let Some(switch) = switch else { return NONNULL };
                let labels = switch
                    .child_by_field_name("body")
                    .map(named_children)
                    .unwrap_or_default()
                    .into_iter()
                    .flat_map(|case| {
                        children(case)
                            .into_iter()
                            .filter(|part| part.kind() == "switch_label")
                            .collect::<Vec<_>>()
                    });
                let mut labels = labels;
                if labels.any(holds_null) && !holds_null(node) {
                    if let Some(condition) = switch.child_by_field_name("condition") {
                        self.settle(store, condition, NONNULL);
                    }
                }
                NONNULL
            }
            "parenthesized_expression" => self.value(unwrap(node)),
            "cast_expression" => {
                let primitive = node.child_by_field_name("type").is_some_and(|kind| {
                    matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type")
                });
                match node.child_by_field_name("value") {
                    Some(value) if !primitive => self.value(value),
                    _ => NONNULL,
                }
            }
            "ternary_expression" => {
                let arms = [
                    node.child_by_field_name("consequence"),
                    node.child_by_field_name("alternative"),
                ];
                let known: Vec<u8> = arms.into_iter().flatten().filter_map(|arm| self.known(arm)).collect();
                let joined = self.path(format!("(result {}", node.id()));
                match read(store, joined) {
                    ABSENT => known.into_iter().reduce(least_upper).unwrap_or(NONNULL),
                    value => value,
                }
            }
            "switch_expression" => {
                let results = self.cfg.results.get(&node.id()).cloned().unwrap_or_default();
                let known: Vec<u8> = results.iter().filter_map(|result| self.known(*result)).collect();
                let joined = self.path(format!("(result {}", node.id()));
                match read(store, joined) {
                    ABSENT => known.into_iter().reduce(least_upper).unwrap_or(NONNULL),
                    value => value,
                }
            }
            "array_access" => {
                if let Some(array) = node.child_by_field_name("array") {
                    self.settle(store, array, NONNULL);
                }
                NONNULL
            }
            "lambda_expression"
            | "object_creation_expression"
            | "class_declaration"
            | "record_declaration"
            | "enum_declaration"
            | "interface_declaration" => {
                let known: Vec<(String, u8)> = self
                    .paths
                    .iter()
                    .filter(|(name, _)| !name.contains('('))
                    .map(|(name, path)| (name.clone(), read(store, *path)))
                    .filter(|(_, value)| *value != ABSENT)
                    .collect();
                self.inner.insert(node.id(), known);
                NONNULL
            }
            _ => NONNULL,
        }
    }

    fn call(&mut self, node: Node<'t>, store: &mut Store) -> u8 {
        let resolver = self.context.resolver;
        let found = resolver.resolve_call(node);
        let object = node.child_by_field_name("object");
        let fixed = match (&found, object) {
            (Some(call), _) => call.method.is_static,
            (None, Some(object)) => matches!(resolver.receiver(object), Some(Receiver::Static(_)) | None),
            (None, None) => true,
        };
        if let (false, Some(object)) = (fixed, object) {
            self.settle(store, object, NONNULL);
        }
        let Some(call) = found else { return NONNULL };
        let arguments = Self::arguments(node);
        for position in modelled(resolver, models::FAIL_IF_NULL_PARAMETERS, &call) {
            if let Some(argument) = arguments.get(position) {
                self.settle(store, *argument, NONNULL);
            }
        }
        for (target, side) in self.contract_updates(&call, &arguments) {
            if side == contracts::Side::Both {
                self.settle(store, target, NONNULL);
            }
        }
        if self.carried(&call, &arguments).is_some() {
            let (holds, fails) = self.sides(node, &store.clone());
            let mut merged = Some(holds);
            join(&mut merged, &fails);
            *store = merged.unwrap_or_default();
        }
        if (map_method(resolver, &call, "put", 2) || map_method(resolver, &call, "putIfAbsent", 2))
            && arguments.len() == 2
        {
            let value = self.value(arguments[1]);
            if let Some(path) = self.map_path(node, arguments[0]) {
                write(store, path, value);
            }
        }
        if map_method(resolver, &call, "computeIfAbsent", 2) && arguments.len() == 2 {
            if let Some(path) = self.map_path(node, arguments[0]) {
                write(store, path, NONNULL);
            }
        }
        if let (Some((class, field)), [argument]) =
            (map_fills::helper_fills(self.context, node, &call), arguments.as_slice())
        {
            if let Some(key) = self.key(*argument) {
                let base = if field.flags & flag::STATIC != 0 {
                    format!("{class}.{}", field.name)
                } else {
                    format!("this.{}", field.name)
                };
                let path = self.path(format!("{base}.get[{key}]"));
                write(store, path, NONNULL);
            }
        }
        if map_method(resolver, &call, "remove", 1) && arguments.len() == 1 {
            let known = self
                .map_path(node, arguments[0])
                .map(|path| read(store, path))
                .filter(|value| *value != ABSENT);
            if let Some(path) = self.map_path(node, arguments[0]) {
                write(store, path, NULLABLE);
            }
            return known.unwrap_or(NULLABLE);
        }
        let depends = modelled(resolver, models::NULL_IMPLIES_NULL_PARAMETERS, &call);
        if !depends.is_empty() {
            let any = depends.iter().any(|position| {
                arguments
                    .get(*position)
                    .is_some_and(|argument| self.value(*argument) != NONNULL)
            });
            return if any {
                self.known_or(store, node, NULLABLE)
            } else {
                NONNULL
            };
        }
        let loose = !annotated(self.context, &call.declaring);
        if has_model(resolver, models::NONNULL_RETURNS, &call, loose) {
            return NONNULL;
        }
        if map_method(resolver, &call, "get", 1)
            && (map_fills::filled_for_every_key(self.context, node) || partitions::holds_both_keys(self.context, node))
        {
            return NONNULL;
        }
        let context = self.context;
        let promised = promises_value(context, &call, &arguments, |argument| self.value(argument) == NONNULL);
        if nullable_model(resolver, &call, loose) || !loose && call.method.flags & flag::NULLABLE != 0 && !promised {
            return self.known_or(store, node, NULLABLE);
        }
        NONNULL
    }

    /// The last argument whose then and else stores a boolean call keeps as its own, as the Checker Framework's
    /// flow passes a test's two stores on to the next step: none when the varargs array is built for the call.
    fn carried(&self, call: &Call, arguments: &[Node<'t>]) -> Option<Node<'t>> {
        if call.method.returns.name() != "boolean" {
            return None;
        }
        let context = self.context;
        let whole = || arguments.last().is_some_and(|last| whole_array(context, call, *last));
        if contracts::packed(call, arguments.len(), whole) {
            return None;
        }
        let last = unwrap(*arguments.last()?);
        let test = match last.kind() {
            "binary_expression" => last
                .child_by_field_name("operator")
                .is_some_and(|operator| matches!(operator.kind(), "==" | "!=")),
            kind => matches!(kind, "instanceof_expression" | "method_invocation"),
        };
        test.then_some(last)
    }

    /// The arguments a contract clause fixes to non-null, with the side where it does; a cast has no access path.
    fn contract_updates(&self, call: &Call, arguments: &[Node<'t>]) -> Vec<(Node<'t>, contracts::Side)> {
        let context = self.context;
        let whole = || arguments.last().is_some_and(|last| whole_array(context, call, *last));
        let found = contracts::updates(
            call,
            arguments,
            whole,
            |node| boolean_constant(context, node),
            |node| self.value(unwrap(node)),
        );
        found
            .into_iter()
            .map(|(target, side)| (unwrap(target), side))
            .filter(|(target, _)| target.kind() != "cast_expression")
            .collect()
    }

    fn map_path(&mut self, call: Node, key: Node) -> Option<usize> {
        let key = self.key(key)?;
        let base = match call.child_by_field_name("object") {
            Some(object) => self.base(object)?,
            None => "this".to_string(),
        };
        Some(self.path(format!("{base}.get[{key}]")))
    }

    /// What a test tells each side: the store when it holds and when it does not.
    fn sides(&mut self, test: Node<'t>, store: &Store) -> (Store, Store) {
        let (mut holds, mut fails) = (store.clone(), store.clone());
        let resolver = self.context.resolver;
        match test.kind() {
            "binary_expression" => {
                let operator = test.child_by_field_name("operator").map(|operator| operator.kind());
                let (Some(left), Some(right)) = (test.child_by_field_name("left"), test.child_by_field_name("right"))
                else {
                    return (holds, fails);
                };
                if !matches!(operator, Some("==" | "!=")) {
                    return (holds, fails);
                }
                let (left_value, right_value) = (self.value(left), self.value(right));
                let (same, other) = if operator == Some("==") {
                    (&mut holds, &mut fails)
                } else {
                    (&mut fails, &mut holds)
                };
                let unequal = |value: u8| if value == NULL { NONNULL } else { NULLABLE };
                for (side, other_side, own, opposite) in [
                    (left, right, left_value, right_value),
                    (right, left, right_value, left_value),
                ] {
                    // A boxed value compared with a primitive is unboxed first: the comparison says nothing about it.
                    if self.boxed(side) && self.primitive(other_side) {
                        continue;
                    }
                    let side = match unwrap(side) {
                        assigned if assigned.kind() == "assignment_expression" => {
                            assigned.child_by_field_name("left").unwrap_or(assigned)
                        }
                        plain => plain,
                    };
                    if let Some(path) = self.path_of(side) {
                        write(same, path, greatest_lower(left_value, right_value));
                        write(other, path, greatest_lower(own, unequal(opposite)));
                    }
                }
            }
            "instanceof_expression" => {
                if let Some(left) = test.child_by_field_name("left") {
                    self.settle(&mut holds, left, NONNULL);
                }
            }
            "method_invocation" => {
                let Some(call) = resolver.resolve_call(test) else {
                    return (holds, fails);
                };
                let arguments = Self::arguments(test);
                if let Some(last) = self.carried(&call, &arguments) {
                    (holds, fails) = self.sides(last, store);
                }
                for position in modelled(resolver, models::NULL_IMPLIES_TRUE_PARAMETERS, &call) {
                    if let Some(argument) = arguments.get(position) {
                        self.settle(&mut fails, *argument, NONNULL);
                    }
                }
                for position in modelled(resolver, models::NULL_IMPLIES_FALSE_PARAMETERS, &call) {
                    if let Some(argument) = arguments.get(position) {
                        self.settle(&mut holds, *argument, NONNULL);
                    }
                }
                for (target, side) in self.contract_updates(&call, &arguments) {
                    match side {
                        contracts::Side::Then => self.settle(&mut holds, target, NONNULL),
                        contracts::Side::Else => self.settle(&mut fails, target, NONNULL),
                        contracts::Side::Both => {}
                    }
                }
                if map_method(resolver, &call, "containsKey", 1) && arguments.len() == 1 {
                    if let Some(path) = self.map_path(test, arguments[0]) {
                        write(&mut holds, path, NONNULL);
                    }
                }
            }
            _ => {}
        }
        (holds, fails)
    }

    /// The exception types a step can throw, as the Checker Framework's flow graph has them: declared
    /// exceptions and the unchecked roots for a call, a null pointer exception for a dereference.
    fn thrown(&self, node: Node) -> Vec<String> {
        let resolver = self.context.resolver;
        let unchecked = || vec!["java.lang.RuntimeException".to_string(), "java.lang.Error".to_string()];
        let null_pointer = "java.lang.NullPointerException".to_string();
        // Array creation, integral division, unboxing and array access carry the unchecked roots in the
        // Checker Framework's graph, so a handler for `Error` or `Throwable` is live after them.
        let integral_division = node.kind() == "binary_expression"
            && node
                .child_by_field_name("operator")
                .is_some_and(|operator| matches!(operator.kind(), "/" | "%"))
            && resolver
                .type_of(node)
                .is_some_and(|kind| matches!(kind.name().as_str(), "int" | "long" | "short" | "byte" | "char"));
        if node.kind() == "array_creation_expression" || integral_division || self.unboxed_place(node) {
            return unchecked();
        }
        match node.kind() {
            "method_invocation" | "object_creation_expression" | "explicit_constructor_invocation" => {
                match resolver.call_formals(node) {
                    Some((call, _)) => {
                        let named = |kind: &Type| match kind {
                            Type::Class(name, _) if name != "?" => Some(name.clone()),
                            _ => None,
                        };
                        let mut all: Vec<String> = call.method.throws.iter().filter_map(named).collect();
                        all.extend(unchecked());
                        all
                    }
                    None => unchecked(),
                }
            }
            // A read through `this` cannot throw.
            "field_access"
                if !self.fixed(node, self.field(node))
                    && node
                        .child_by_field_name("object")
                        .is_none_or(|object| strip(object).kind() != "this") =>
            {
                vec![null_pointer]
            }
            "array_access" => {
                let mut all = vec![null_pointer, "java.lang.ArrayIndexOutOfBoundsException".to_string()];
                all.extend(unchecked());
                all
            }
            "cast_expression" => vec!["java.lang.ClassCastException".to_string()],
            "throw_statement" => {
                let value = named_children(node)
                    .into_iter()
                    .find(|part| !part.kind().ends_with("comment"));
                let kind = value.and_then(|value| resolver.type_of(value)).map(|kind| kind.name());
                vec![kind.unwrap_or_else(|| "java.lang.Throwable".to_string())]
            }
            _ => Vec::new(),
        }
    }

    /// The handler blocks an exception of one of these types can reach: in each enclosing `try`, a handler
    /// that surely catches it ends the search, one that may catch it does not.
    fn landings(&self, frames: &[Vec<cfg::Catch<'t>>], thrown: &[String]) -> Vec<usize> {
        let resolver = self.context.resolver;
        let mut found = Vec::new();
        for exception in thrown {
            'frames: for frame in frames {
                for handler in frame {
                    if handler.types.is_empty() {
                        found.push(handler.block);
                        break 'frames;
                    }
                    for written in &handler.types {
                        let Some(caught) = resolver.type_node(*written).map(|kind| kind.name()) else {
                            found.push(handler.block);
                            continue;
                        };
                        if resolver.index.is_subtype(exception, &caught) {
                            found.push(handler.block);
                            break 'frames;
                        }
                        if resolver.index.is_subtype(&caught, exception) {
                            found.push(handler.block);
                        }
                    }
                }
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Evaluates one step: its value, and what the store knows afterwards.
    fn advance(&mut self, node: Node<'t>, store: &mut Store) {
        let value = self.step(node, store);
        self.values.insert((node.id(), self.copy), value);
        if traced(self.context, node, "steps") {
            let (name, line) = (self.name_of(node), node.start_position().row + 1);
            eprintln!(
                "TRACE {line} copy {} {} `{}` = {value} unboxes {} path {name:?}",
                self.copy,
                node.kind(),
                self.text(node).lines().next().unwrap_or(""),
                self.unboxes(node)
            );
        }
        if self.unboxes(node) {
            self.settle(store, node, NONNULL);
        }
        if let Some(owner) = self.owner(node) {
            let path = self.path(format!("(result {owner}"));
            write(store, path, value);
        }
    }

    fn run(&mut self, start: Store) -> Vec<Option<Store>> {
        let count = self.cfg.blocks.len();
        let mut inputs: Vec<Option<Store>> = vec![None; count];
        inputs[0] = Some(start);
        let mut queued = vec![false; count];
        let mut queue = VecDeque::from([0usize]);
        queued[0] = true;
        let mut rounds = 0usize;
        while let Some(block) = queue.pop_front() {
            queued[block] = false;
            rounds += 1;
            if rounds > 200 * count + 1000 {
                break;
            }
            let Some(mut store) = inputs[block].clone() else {
                continue;
            };
            self.copy = self.cfg.blocks[block].copy;
            let mut reach = |inputs: &mut Vec<Option<Store>>, to: usize, store: &Store| {
                if join(&mut inputs[to], store) && !queued[to] {
                    queued[to] = true;
                    queue.push_back(to);
                }
            };
            let catches = self.cfg.blocks[block].catches.clone();
            for position in 0..self.cfg.blocks[block].steps.len() {
                let node = self.cfg.blocks[block].steps[position];
                // An exception leaves with what was known just before the step that throws it.
                if !catches.is_empty() {
                    for handler in self.landings(&catches, &self.thrown(node)) {
                        reach(&mut inputs, handler, &store);
                    }
                }
                self.advance(node, &mut store);
            }
            match &self.cfg.blocks[block].exit {
                Exit::End => {}
                Exit::Jump(to) => reach(&mut inputs, *to, &store),
                Exit::Any(all) => {
                    for to in all.clone() {
                        reach(&mut inputs, to, &store);
                    }
                }
                Exit::Branch(test, holds, fails) => {
                    let (test, holds, fails) = (*test, *holds, *fails);
                    if self.unboxed_test(test) {
                        self.settle(&mut store, test, NONNULL);
                    }
                    let (when_holds, when_fails) = self.sides(test, &store);
                    reach(&mut inputs, holds, &when_holds);
                    reach(&mut inputs, fails, &when_fails);
                }
            }
        }
        inputs
    }

    fn may_be_null(&mut self, expression: Node) -> bool {
        let expression = strip(expression);
        let resolver = self.context.resolver;
        let possible = match expression.kind() {
            "null_literal" => return true,
            "identifier" => match resolver.binding(expression, self.text(expression)) {
                Some(Binding::Local(_)) => self.component(expression).is_none_or(|nullable| nullable),
                Some(Binding::Field(_, class, field)) => field.constant.is_none() && self.nullable_field(class, field),
                None => false,
            },
            "field_access" => self
                .field(expression)
                .is_some_and(|(class, field, _)| field.constant.is_none() && self.nullable_field(class, field)),
            "method_invocation" => match resolver.resolve_call(expression) {
                Some(call) => {
                    let loose = !annotated(self.context, &call.declaring);
                    let arguments = expression
                        .child_by_field_name("arguments")
                        .map(crate::engine::source::named_children)
                        .unwrap_or_default();
                    if !loose && call.method.flags & flag::NULLABLE != 0 {
                        let context = self.context;
                        let promised =
                            promises_value(context, &call, &arguments, |argument| !self.may_be_null(argument));
                        !has_model(resolver, models::NONNULL_RETURNS, &call, loose) && !promised
                    } else {
                        nullable_model(resolver, &call, loose)
                            || !modelled(resolver, models::NULL_IMPLIES_NULL_PARAMETERS, &call).is_empty()
                    }
                }
                None => false,
            },
            "ternary_expression" => {
                !matches!(resolver.type_of(expression), Some(Type::Primitive(_)))
                    && !self.numeric_conditional(expression)
            }
            "switch_expression" => !matches!(resolver.type_of(expression), Some(Type::Primitive(_))),
            "assignment_expression" => expression
                .child_by_field_name("operator")
                .is_some_and(|operator| operator.kind() == "="),
            _ => false,
        };
        possible && matches!(self.known(expression), Some(NULL | NULLABLE))
    }
}

/// Whether a `@Contract` clause promises a result that is not null for this call, as NullAway's contract handler
/// forces the result to non-null: the clause names one value per parameter, counting the arguments a variable
/// arity call packs into one array, and every value it names is already known to hold.
fn promises_value<'t>(
    context: &Context,
    call: &Call,
    arguments: &[Node<'t>],
    mut known: impl FnMut(Node<'t>) -> bool,
) -> bool {
    let formals = call.method.parameters.len();
    let packed = call.method.varargs
        && !(arguments.len() == formals && arguments.last().is_some_and(|last| whole_array(context, call, *last)));
    call.method.contract.split(';').any(|clause| {
        let Some((given, result)) = clause.split_once("->") else {
            return false;
        };
        let given: Vec<&str> = if given.trim().is_empty() {
            Vec::new()
        } else {
            given.split(',').map(str::trim).collect()
        };
        result.trim() == "!null"
            && given.len() == formals
            && given.iter().enumerate().all(|(at, part)| match *part {
                "_" => true,
                "!null" if packed && at + 1 == formals => true,
                "!null" => arguments.get(at).is_some_and(|argument| known(*argument)),
                "true" | "false" => arguments
                    .get(at)
                    .is_some_and(|argument| holds(context, *argument, *part == "true", &mut known)),
                _ => false,
            })
    })
}

/// Whether a boolean argument is known to have this value: a compile-time constant, or a check of a value against
/// null whose answer the known non-null values settle.
fn holds<'t>(context: &Context, argument: Node<'t>, wanted: bool, known: &mut impl FnMut(Node<'t>) -> bool) -> bool {
    if let Some(value) = boolean_constant(context, argument) {
        return value == wanted;
    }
    let argument = unwrap(argument);
    let Some(operator) = argument
        .child_by_field_name("operator")
        .map(|operator| context.text(operator))
        .filter(|_| argument.kind() == "binary_expression")
    else {
        return false;
    };
    let sides = (
        argument.child_by_field_name("left"),
        argument.child_by_field_name("right"),
    );
    let target = match sides {
        (Some(left), Some(right)) if unwrap(right).kind() == "null_literal" => left,
        (Some(left), Some(right)) if unwrap(left).kind() == "null_literal" => right,
        _ => return false,
    };
    let not_null = match operator {
        "!=" => wanted,
        "==" => !wanted,
        _ => return false,
    };
    not_null && known(target)
}

fn boolean_constant(context: &Context, expression: Node) -> Option<bool> {
    let expression = unwrap(expression);
    match expression.kind() {
        "true" => Some(true),
        "false" => Some(false),
        "unary_expression"
            if expression
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "!") =>
        {
            boolean_constant(context, expression.child_by_field_name("operand")?).map(|value| !value)
        }
        "identifier" | "field_access" => context
            .resolver
            .constant_string(expression)
            .and_then(|value| value.parse().ok()),
        _ => None,
    }
}

/// Whether the last argument of a variable arity call is passed as the array itself rather than as an element.
pub(super) fn whole_array(context: &Context, call: &Call, argument: Node) -> bool {
    let dimensions = |mut kind: &Type| {
        let mut count = 0;
        while let Type::Array(element) = kind {
            count += 1;
            kind = element;
        }
        count
    };
    unwrap(argument).kind() == "null_literal"
        || match (call.method.parameters.last(), context.resolver.type_of(argument)) {
            (Some(formal), Some(given)) => dimensions(&given) >= dimensions(formal) && dimensions(formal) > 0,
            _ => false,
        }
}

fn arity(written: &str) -> usize {
    if written.is_empty() {
        0
    } else {
        written.split(',').count()
    }
}

fn fits(resolver: &crate::java::types::scope::Resolver, row: &models::Model, call: &Call, inherited: bool) -> bool {
    let same_types = || {
        row.2.split(',').zip(&call.method.parameters).all(|(written, kind)| {
            let written = written.trim();
            !written.contains('.') || written.ends_with("[]") || written.ends_with("...") || written == kind.name()
        })
    };
    let creates = call.method.name == "<init>" && row.0 == call.declaring && row.0.rsplit('.').next() == Some(row.1);
    (row.1 == call.method.name || creates)
        && arity(row.2) == call.method.parameters.len()
        && (row.2.is_empty() || same_types())
        && (row.0 == call.declaring
            || inherited && resolver.index.is_subtype(&call.declaring, row.0)
            || resolver.index.is_subtype(row.0, &call.declaring) && inherited)
}

/// The parameter positions a table names for the called method.
fn modelled(resolver: &crate::java::types::scope::Resolver, table: &[models::Model], call: &Call) -> Vec<usize> {
    table
        .iter()
        .filter(|row| fits(resolver, row, call, true))
        .map(|row| row.3)
        .collect()
}

fn has_model(
    resolver: &crate::java::types::scope::Resolver,
    table: &[models::Model],
    call: &Call,
    inherited: bool,
) -> bool {
    table.iter().any(|row| fits(resolver, row, call, inherited))
}

fn nullable_model(resolver: &crate::java::types::scope::Resolver, call: &Call, inherited: bool) -> bool {
    has_model(resolver, models::ALWAYS_NULLABLE_RETURNS, call, inherited)
        || has_model(
            resolver,
            models::NULLABLE_RETURNS_JSPECIFY_MODE_DISABLED,
            call,
            inherited,
        )
}

fn map_method(resolver: &crate::java::types::scope::Resolver, call: &Call, name: &str, parameters: usize) -> bool {
    call.method.name == name
        && call.method.parameters.len() == parameters
        && (call.declaring == "java.util.Map" || resolver.index.is_subtype(&call.declaring, "java.util.Map"))
}

/// What the flow graph adds after a call: Guava's `checkState` and `checkArgument` throw unless their first
/// argument holds, then each `fail` clause of the called method's contract.
fn guard(context: &Context, call: Node) -> Vec<Guard> {
    let Some(found) = context.resolver.resolve_call(call) else {
        return Vec::new();
    };
    let name = call.child_by_field_name("name").map(|name| context.text(name));
    let arguments = Flow::arguments(call);
    let mut guards = Vec::new();
    if matches!(name, Some("checkState" | "checkArgument"))
        && found.declaring == "com.google.common.base.Preconditions"
        && !arguments.is_empty()
    {
        guards.push(Guard::Unless(0));
    }
    let whole = || arguments.last().is_some_and(|last| whole_array(context, &found, *last));
    guards.extend(contracts::guards(&found, arguments.len(), whole));
    guards
}

/// The body to analyse for a node that starts one, and where its parameters are.
fn unit<'t>(node: Node<'t>) -> Option<(Node<'t>, Option<Node<'t>>)> {
    match node.tag() {
        "method_declaration" | "constructor_declaration" | "compact_constructor_declaration" | "lambda_expression" => {
            Some((
                node.child_by_field_name("body")?,
                node.child_by_field_name("parameters"),
            ))
        }
        "enum_constant" => Some((node.child_by_field_name("arguments")?, None)),
        "static_initializer" => Some((children(node).into_iter().find(|part| part.kind() == "block")?, None)),
        "block"
            if parent(node).is_some_and(|above| matches!(above.kind(), "class_body" | "enum_body_declarations")) =>
        {
            Some((node, None))
        }
        "variable_declarator"
            if parent(node)
                .is_some_and(|above| matches!(above.kind(), "field_declaration" | "constant_declaration")) =>
        {
            Some((node.child_by_field_name("value")?, None))
        }
        _ => None,
    }
}

/// The node whose recorded facts a body starts from: the lambda itself, or the class inside a method that holds it.
fn surroundings(node: Node) -> Option<usize> {
    if node.kind() == "lambda_expression" {
        return Some(node.id());
    }
    let mut current = parent(node);
    while let Some(at) = current {
        match at.kind() {
            "class_body" => match parent(at) {
                Some(above) if above.kind() == "object_creation_expression" => return Some(above.id()),
                Some(above)
                    if parent(above).is_some_and(|outer| {
                        !matches!(
                            outer.kind(),
                            "class_body" | "program" | "interface_body" | "enum_body_declarations"
                        )
                    }) =>
                {
                    return Some(above.id());
                }
                _ => return None,
            },
            "interface_body" | "enum_body" | "annotation_type_body" => return None,
            _ => current = parent(at),
        }
    }
    None
}

/// Whether the nearest `@NullMarked` or `@NullUnmarked` around a node is the second, on the code or else on
/// its package: such code is not checked.
fn unmarked(context: &Context, node: Node) -> bool {
    let mut current = Some(node);
    while let Some(at) = current {
        let names = crate::java::helpers::annotation_names(context.file, at);
        let last = |name: &&str| name.rsplit('.').next().unwrap_or_default().to_string();
        if names.iter().any(|name| last(name) == "NullUnmarked") {
            return true;
        }
        if names.iter().any(|name| last(name) == "NullMarked") {
            return false;
        }
        current = parent(at);
    }
    let package = context.resolver.scope.package.as_str();
    let packages = annotated_packages(context);
    let listed = packages.is_empty()
        || packages.iter().any(|one| {
            package
                .strip_prefix(one.as_str())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        });
    let on_package = context
        .resolver
        .index
        .get(&format!("{package}.package-info"))
        .map_or(0, |info| info.flags);
    on_package & flag::NULL_UNMARKED != 0 || !listed && on_package & flag::NULL_MARKED == 0
}

pub fn null_away(context: &Context, root: Node) {
    if root.tag() != "program" {
        return;
    }
    let mut inner: HashMap<usize, Vec<(String, u8)>> = HashMap::new();
    let mut reported = Seen::new();
    let mut streamed: HashMap<usize, Vec<String>> = HashMap::new();
    let mut summary = fields::Summary::default();
    walk(root, |node| {
        if node.tag() == "method_declaration" && !unmarked(context, node) {
            sites::overriding(context, node);
        }
        if matches!(node.tag(), "lambda_expression" | "method_reference") && !unmarked(context, node) {
            functional::standing_in(context, node);
        }
        let Some((body, parameters)) = unit(node) else { return };
        let unit_node = node;
        if unmarked(context, node) {
            return;
        }
        let cfg = cfg::build(context.file, body, &|call| guard(context, call));
        let owners = cfg
            .results
            .iter()
            .flat_map(|(switch, results)| results.iter().map(|result| (result.id(), *switch)))
            .collect();
        let mut flow = Flow {
            context,
            cfg,
            paths: HashMap::new(),
            values: HashMap::new(),
            copy: 0,
            locals: Default::default(),
            inner: HashMap::new(),
            owners,
        };
        let mut start = Store::new();
        if let Some(known) = surroundings(node).and_then(|key| inner.get(&key)) {
            for (name, value) in known {
                if !name.contains('.') {
                    flow.locals.insert(name.clone());
                }
                let path = flow.path(name.clone());
                write(&mut start, path, *value);
            }
        }
        let parameters = match node.kind() {
            "compact_constructor_declaration" => parent(node)
                .and_then(parent)
                .and_then(|record| record.child_by_field_name("parameters")),
            _ => parameters,
        };
        // An implicitly typed lambda parameter takes what the functional interface's method says about it.
        let inherited: u64 = if node.kind() == "lambda_expression" {
            let target = context.resolver.lambda_target(node);
            let found = target
                .as_ref()
                .and_then(|target| context.resolver.index.functional_method(&target.name()));
            found.map_or(0, |(declaring, method)| {
                sites::accepted(context, &declaring.name, method)
            })
        } else {
            0
        };
        let mut implicit = 0usize;
        for parameter in parameters.map(children).unwrap_or_default() {
            let (name, nullable) = match parameter.kind() {
                "identifier" => {
                    implicit += 1;
                    (
                        Some(parameter),
                        implicit <= 64 && inherited & (1 << (implicit - 1)) != 0,
                    )
                }
                "formal_parameter" | "spread_parameter" => {
                    let name = parameter.child_by_field_name("name").or_else(|| {
                        children(parameter)
                            .into_iter()
                            .find(|part| part.kind() == "variable_declarator")
                            .and_then(|part| part.child_by_field_name("name"))
                    });
                    let nullable = if parameter.kind() == "formal_parameter" {
                        crate::java::helpers::marked_nullable(context.file, parameter)
                    } else {
                        crate::java::helpers::spread_marked_nullable(context.file, parameter)
                    };
                    (name, nullable)
                }
                _ => (None, false),
            };
            if let Some(name) = name {
                let path = flow.local(name);
                write(&mut start, path, if nullable { NULLABLE } else { NONNULL });
            }
        }
        if let Some(parameters) = parameters.filter(|parameters| parameters.kind() == "identifier") {
            let path = flow.local(parameters);
            write(&mut start, path, if inherited & 1 != 0 { NULLABLE } else { NONNULL });
        }
        for name in streamed.get(&node.id()).into_iter().flatten() {
            let path = flow.path(name.clone());
            write(&mut start, path, NONNULL);
        }
        let inputs = flow.run(start);
        if let Some(taker) = Some(node)
            .filter(|node| node.kind() == "lambda_expression")
            .and_then(|node| streams::taker(context, node))
        {
            if let Some(to) = streams::parameter_names(context, taker).into_iter().next() {
                let held = flow.passed(&inputs, node, to);
                streamed.insert(taker.id(), held);
            }
        }
        let wanted = fields::wanted(context, unit_node);
        if wanted.0 || wanted.1 {
            flow.observe(&inputs, unit_node, wanted, &mut summary);
        }
        for block in 0..flow.cfg.blocks.len() {
            flow.copy = flow.cfg.blocks[block].copy;
            for position in 0..flow.cfg.blocks[block].steps.len() {
                let node = flow.cfg.blocks[block].steps[position];
                flow.sites(node, unit_node, &mut reported);
                if flow.unboxes(node) {
                    flow.unboxing(node, &mut reported);
                }
                // `tray.tag = tag` writes through `tray`: the field access on the left is no step of its own, the
                // assignment is, and the write dereferences `tray` as a read would.
                let written = node
                    .child_by_field_name("left")
                    .filter(|left| left.kind() == "field_access");
                let site = if node.kind() == "assignment_expression" {
                    written.unwrap_or(node)
                } else {
                    node
                };
                let (object, mark) = match site.kind() {
                    "field_access" | "method_invocation" => (site.child_by_field_name("object"), "."),
                    "array_access" => (site.child_by_field_name("array"), "["),
                    "method_reference" => (named_children(site).into_iter().next(), "::"),
                    _ => continue,
                };
                let Some(object) = object else { continue };
                if !flow.may_be_null(object) || !reported.insert((site.id(), DEREFERENCED)) {
                    continue;
                }
                let after = |part: &Node| part.kind() == mark && part.start_byte() >= object.end_byte();
                let sign = children(site).into_iter().find(after);
                let at = sign
                    .filter(|_| mark != "::")
                    .map_or(site.start_byte(), |sign| sign.start_byte());
                let message = format!("dereferenced expression '{}' is @Nullable", context.text(object));
                context.report("NullAway", site, at, &message);
            }
        }
        for block in 0..flow.cfg.blocks.len() {
            if let Exit::Branch(test, _, _) = &flow.cfg.blocks[block].exit {
                let test = *test;
                flow.copy = flow.cfg.blocks[block].copy;
                if flow.unboxed_test(test) {
                    flow.unboxing_test(test, &mut reported);
                }
            }
        }
        flow.copy = 0;
        match unit_node.kind() {
            "variable_declarator" => flow.initialized(unit_node),
            "lambda_expression" => flow.lambda_value(unit_node),
            "enum_constant" => flow.sites(unit_node, unit_node, &mut reported),
            _ => {}
        }
        inner.extend(flow.inner);
    });
    fields::check(context, root, &summary);
}
