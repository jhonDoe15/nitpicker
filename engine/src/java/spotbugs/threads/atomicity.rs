//! SharedVariableAtomicityDetector, measured: a write of a primitive field the class declares, made outside locked code
//! in a method, is reported when another method reads the field outside locked code (`x++` and `x += v` read it too). A
//! non-static field counts only when written on the object in local slot 0: `this` in a method, the first parameter of
//! a static method. The write is a non-atomic operation when `order.rs` says so (`volatile` fields too), else, for
//! fields that are not `volatile`, a write of a `long` or `double`, else a stale write. One finding per method, field
//! and pattern, at the first such write. Outside `--spotbugs-exact` a read made under the same single entry as the
//! write, when that entry is a job's `run()` or `call()` (`entries.rs`), does not count: both run on one thread.
use super::super::{Context, names, place};
use super::{Method, order, own_field};
use crate::java::flow::cfg::{self, Exit};
use crate::java::types::expr::{Binding, unwrap};
use crate::java::types::model::{Type, flag};
use std::collections::{BTreeSet, HashMap, HashSet};
use tree_sitter::Node;

type Key = (String, String);

struct Write<'a> {
    method: usize,
    node: Node<'a>,
    key: Key,
}

/// Whether the object a field is written on is the value of local slot 0.
fn on_slot_zero(context: &Context, method: Node, target: Node) -> bool {
    let target = unwrap(target);
    if target.kind() == "identifier" {
        return !crate::java::helpers::has_modifier(method, "static");
    }
    let Some(object) = target.child_by_field_name("object").map(unwrap) else {
        return false;
    };
    match object.kind() {
        "this" => true,
        "identifier" => holds_slot_zero(context, method, object),
        _ => false,
    }
}

fn value_is_slot_zero(context: &Context, is_static: bool, node: Node, held: &BTreeSet<String>) -> bool {
    let node = unwrap(node);
    match node.kind() {
        "this" => !is_static,
        "identifier" => {
            held.contains(context.text(node))
                && matches!(
                    context.resolver.binding(node, context.text(node)),
                    Some(Binding::Local(_))
                )
        }
        "assignment_expression" => {
            node.child_by_field_name("operator").is_some_and(|op| op.kind() == "=")
                && node
                    .child_by_field_name("right")
                    .is_some_and(|right| value_is_slot_zero(context, is_static, right, held))
        }
        _ => false,
    }
}

fn apply_slot_zero(context: &Context, is_static: bool, step: Node, held: &mut BTreeSet<String>) {
    match step.kind() {
        "variable_declarator" => {
            let Some(name) = step.child_by_field_name("name") else {
                return;
            };
            let key = context.text(name);
            if step
                .child_by_field_name("value")
                .is_some_and(|value| value_is_slot_zero(context, is_static, value, held))
            {
                held.insert(key.to_string());
            } else {
                held.remove(key);
            }
        }
        "assignment_expression" => {
            let Some(left) = step.child_by_field_name("left").map(unwrap) else {
                return;
            };
            if left.kind() != "identifier"
                || !matches!(
                    context.resolver.binding(left, context.text(left)),
                    Some(Binding::Local(_))
                )
            {
                return;
            }
            let key = context.text(left);
            let plain = step.child_by_field_name("operator").is_some_and(|op| op.kind() == "=");
            if plain
                && step
                    .child_by_field_name("right")
                    .is_some_and(|right| value_is_slot_zero(context, is_static, right, held))
            {
                held.insert(key.to_string());
            } else {
                held.remove(key);
            }
        }
        "update_expression" => {
            if let Some(operand) = step.named_child(0).map(unwrap)
                && operand.kind() == "identifier"
                && matches!(
                    context.resolver.binding(operand, context.text(operand)),
                    Some(Binding::Local(_))
                )
            {
                held.remove(context.text(operand));
            }
        }
        "catch_formal_parameter" => {
            if let Some(name) = step.child_by_field_name("name") {
                held.remove(context.text(name));
            }
        }
        _ => {}
    }
}

/// Whether `local` holds the value of local slot 0 (`this` in an instance method, the first parameter in a static
/// method) on every path that reaches it.
fn holds_slot_zero(context: &Context, method: Node, local: Node) -> bool {
    if !matches!(
        context.resolver.binding(local, context.text(local)),
        Some(Binding::Local(_))
    ) {
        return false;
    }
    let Some(body) = method.child_by_field_name("body") else {
        return false;
    };
    let is_static = crate::java::helpers::has_modifier(method, "static");
    let start = if is_static {
        first_parameter(context, method).into_iter().collect()
    } else {
        BTreeSet::new()
    };
    let holders = Holders {
        context,
        is_static,
        graph: cfg::build(context.file, body, &|_| Vec::new()),
    };
    holders.always_hold(&holders.settle(start), local)
}

fn first_parameter(context: &Context, method: Node) -> Option<String> {
    let parameters = method.child_by_field_name("parameters")?;
    let mut cursor = parameters.walk();
    let first = parameters
        .named_children(&mut cursor)
        .find(|part| part.kind().ends_with("parameter"))?;
    Some(context.text(first.child_by_field_name("name")?).to_string())
}

/// The locals of a method that hold the value of local slot 0.
struct Holders<'c, 'a, 't> {
    context: &'c Context<'a>,
    is_static: bool,
    graph: cfg::Cfg<'t>,
}

impl Holders<'_, '_, '_> {
    /// The holders at the start of each block that can run.
    fn settle(&self, start: BTreeSet<String>) -> Vec<Option<BTreeSet<String>>> {
        let mut entry = vec![None; self.graph.blocks.len()];
        entry[0] = Some(start);
        let mut changed = true;
        while changed {
            changed = false;
            for block in 0..entry.len() {
                let Some(held) = entry[block].clone() else {
                    continue;
                };
                for (to, value) in self.after(block, held) {
                    let merged: BTreeSet<String> = match &entry[to] {
                        Some(old) => old.intersection(&value).cloned().collect(),
                        None => value,
                    };
                    if entry[to].as_ref() != Some(&merged) {
                        entry[to] = Some(merged);
                        changed = true;
                    }
                }
            }
        }
        entry
    }

    /// The blocks that can run after a block, with the holders there: a handler gets those held all through it.
    fn after(&self, block: usize, mut held: BTreeSet<String>) -> Vec<(usize, BTreeSet<String>)> {
        let block = &self.graph.blocks[block];
        let mut lowest = held.clone();
        for step in &block.steps {
            apply_slot_zero(self.context, self.is_static, *step, &mut held);
            lowest.retain(|name| held.contains(name));
        }
        let next = match &block.exit {
            Exit::End => Vec::new(),
            Exit::Jump(to) => vec![*to],
            Exit::Branch(_, holds, fails) => vec![*holds, *fails],
            Exit::Any(all) => all.clone(),
        };
        let handlers = block
            .catches
            .iter()
            .flatten()
            .map(|catch| (catch.block, lowest.clone()));
        next.into_iter().map(|to| (to, held.clone())).chain(handlers).collect()
    }

    /// Whether a use of a local reads the value of slot 0 each time it runs.
    fn always_hold(&self, entry: &[Option<BTreeSet<String>>], local: Node) -> bool {
        let name = self.context.text(local);
        let mut seen = false;
        let mut always = true;
        for (block, start) in entry.iter().enumerate() {
            let Some(mut held) = start.clone() else {
                continue;
            };
            for step in &self.graph.blocks[block].steps {
                if step.id() == local.id() {
                    seen = true;
                    always &= held.contains(name);
                }
                apply_slot_zero(self.context, self.is_static, *step, &mut held);
            }
        }
        seen && always
    }
}

/// The target of a plain assignment, which is written and not read.
fn plain_target(node: Node) -> bool {
    let Some(holder) = crate::engine::source::parent(node) else {
        return false;
    };
    holder.kind() == "assignment_expression"
        && holder
            .child_by_field_name("left")
            .is_some_and(|left| left.id() == node.id())
        && holder
            .child_by_field_name("operator")
            .is_some_and(|operator| operator.kind() == "=")
}

/// Whether a name is only the field part of `object.name`, or not a value at all.
fn not_a_value(node: Node) -> bool {
    let Some(holder) = crate::engine::source::parent(node) else {
        return true;
    };
    match holder.kind() {
        "field_access" => holder
            .child_by_field_name("field")
            .is_some_and(|field| field.id() == node.id()),
        "method_invocation" => holder
            .child_by_field_name("name")
            .is_some_and(|name| name.id() == node.id()),
        "variable_declarator" => holder
            .child_by_field_name("name")
            .is_some_and(|name| name.id() == node.id()),
        "formal_parameter"
        | "catch_formal_parameter"
        | "labeled_statement"
        | "break_statement"
        | "continue_statement" => true,
        _ => false,
    }
}

/// Non-final field metadata: `Some(Some(prim))` for primitive fields, `Some(None)` for reference fields.
fn shared(context: &Context, key: &Key) -> Option<Option<&'static str>> {
    let (_, field) = context.resolver.index.field(&key.0, &key.1)?;
    if field.flags & flag::FINAL != 0 {
        return None;
    }
    Some(match field.kind {
        Type::Primitive(name) => Some(name),
        _ => None,
    })
}

/// The class whose fields are checked, and what is known of its methods.
pub struct Accesses<'r, 'a> {
    pub context: &'r Context<'a>,
    pub own: &'r str,
    pub methods: &'r [Method<'a>],
    pub entries: &'r super::entries::Entries,
    /// Whether a method runs a node in locked code.
    pub locked: &'r dyn Fn(&Method, Node) -> bool,
    /// Reads that do not count.
    pub own_reads: &'r HashSet<usize>,
}

impl<'a> Accesses<'_, 'a> {
    pub fn report(&self) {
        let readers = self.readers();
        let mut operations: HashMap<usize, HashSet<usize>> = HashMap::new();
        let mut seen = HashSet::new();
        let binary = names::binary(self.context, self.own);
        let simple = binary.rsplit(['.', '$']).next().unwrap_or(self.own);
        for write in self.writes() {
            let read_elsewhere = readers.get(&write.key).is_some_and(|readers| {
                readers.iter().any(|reader| {
                    *reader != write.method && !self.entries.one_thread(*reader, write.method, &write.key)
                })
            });
            if !read_elsewhere {
                continue;
            }
            let found = operations.entry(write.method).or_insert_with(|| {
                self.methods[write.method]
                    .declaration
                    .child_by_field_name("body")
                    .map_or_default(|body| order::operations(self.context, body))
            });
            let operation = found.contains(&write.node.id());
            let Some((pattern, message)) = self.problem(&write, operation, simple) else {
                continue;
            };
            if !seen.insert((pattern, write.method, write.key.1.clone())) {
                continue;
            }
            let mut arguments = vec![write.key.1.clone()];
            if operation {
                arguments.push(simple.to_string());
            }
            self.context.report_listed(
                pattern,
                write.node,
                write_line(self.context, write.node),
                message,
                place::member(self.context, self.own, &write.key.1),
                2,
                arguments,
            );
        }
    }

    /// The methods that read each field outside locked code.
    fn readers(&self) -> HashMap<Key, HashSet<usize>> {
        let mut readers: HashMap<Key, HashSet<usize>> = HashMap::new();
        for (at, method) in self.methods.iter().enumerate() {
            for node in method.nodes.iter().filter(|node| self.is_read(**node)) {
                if let Some(key) = own_field(self.context, self.own, *node)
                    && !(self.locked)(method, *node)
                    && !self.own_reads.contains(&node.id())
                {
                    readers.entry(key).or_default().insert(at);
                }
            }
        }
        readers
    }

    fn is_read(&self, node: Node) -> bool {
        let named = match node.kind() {
            "identifier" => matches!(
                self.context.resolver.binding(node, self.context.text(node)),
                Some(Binding::Field(..))
            ),
            kind => kind == "field_access",
        };
        named && !not_a_value(node) && !plain_target(node)
    }

    /// The writes outside locked code that count, method by method.
    fn writes(&self) -> Vec<Write<'a>> {
        let context = self.context;
        let mut writes = Vec::new();
        for (at, method) in self.methods.iter().enumerate() {
            for node in &method.nodes {
                let target = match node.kind() {
                    "assignment_expression" => node.child_by_field_name("left"),
                    "update_expression" => node.named_child(0),
                    _ => None,
                };
                if let Some(target) = target
                    && let Some(key) = own_field(context, self.own, target)
                    && shared(context, &key).is_some()
                    && !(self.locked)(method, *node)
                    && (on_slot_zero(context, method.declaration, target) || is_static(context, &key))
                {
                    writes.push(Write {
                        method: at,
                        node: *node,
                        key,
                    });
                }
            }
        }
        writes.sort_by_key(|write| (write.method, write.node.end_byte()));
        writes
    }

    /// What is wrong with a write; `operation` says it belongs to an operation that is not atomic.
    fn problem(&self, write: &Write, operation: bool, simple: &str) -> Option<(&'static str, String)> {
        let kind = shared(self.context, &write.key)?;
        let field = &write.key.1;
        if operation {
            return Some((
                "AT_NONATOMIC_OPERATIONS_ON_SHARED_VARIABLE",
                format!("Operation on the \"{field}\" shared variable in \"{simple}\" class is not atomic"),
            ));
        }
        if self.context.volatiles.contains(&write.key) {
            return None;
        }
        Some(match kind? {
            "long" | "double" => (
                "AT_NONATOMIC_64BIT_PRIMITIVE",
                format!("This write of the 64-bit primitive variable \"{field}\" may not be atomic"),
            ),
            _ => (
                "AT_STALE_THREAD_WRITE_OF_PRIMITIVE",
                format!(
                    "Shared primitive variable \"{field}\" in one thread may not yield the value of the most recent write from another thread"
                ),
            ),
        })
    }
}

fn is_static(context: &Context, key: &Key) -> bool {
    context.resolver.index.field_has(&key.0, &key.1, flag::STATIC)
}

/// The calls and conditions javac marks a line for, in the order of their code.
fn marks(context: &Context, node: Node, out: &mut Vec<usize>) {
    match node.kind() {
        "lambda_expression" | "class_body" => return,
        "ternary_expression" => {
            if let Some(condition) = node.child_by_field_name("condition") {
                marks(context, condition, out);
                out.push(context.line(condition));
            }
            for part in ["consequence", "alternative"]
                .iter()
                .filter_map(|part| node.child_by_field_name(part))
            {
                marks(context, part, out);
            }
            return;
        }
        _ => {}
    }
    for part in crate::engine::source::named_children(node) {
        marks(context, part, out);
    }
    if node.kind() == "method_invocation" {
        out.extend(
            node.child_by_field_name("arguments")
                .map(|arguments| context.line(arguments)),
        );
    }
}

/// The line javac gives a field write: the last line it marked before it, from the statement's own line on.
fn write_line(context: &Context, node: Node) -> usize {
    let mut statement = node;
    while let Some(holder) = crate::engine::source::parent(statement) {
        if holder.kind() == "for_statement"
            || holder.kind().ends_with("statement") && holder.kind() != "expression_statement"
            || holder.kind() == "local_variable_declaration"
            || holder.kind() == "block"
        {
            if holder.kind().ends_with("statement") && holder.kind() != "for_statement"
                || holder.kind() == "local_variable_declaration"
            {
                statement = holder;
            }
            break;
        }
        statement = holder;
    }
    let mut lines = Vec::new();
    marks(context, node, &mut lines);
    lines.last().copied().unwrap_or_else(|| context.line(statement))
}
