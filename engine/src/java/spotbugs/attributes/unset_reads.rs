//! NP_UNWRITTEN_FIELD and NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD, measured on test code: a method dereferences an
//! instance field that nothing gives a value (`unset`). One finding for each method and field, at the first
//! dereference in code order, priority 2. A call on it, a field or element of it, a loop over it, a `switch` on it and
//! unboxing count; `throw` and a method reference do not. A comparison with `null`, an `instanceof` or a
//! `synchronized` of the field anywhere before in the method, on any object, turns it off, and so does one of a local
//! variable that holds it. When more than six methods dereference the field, none of them is reported
//! (`unset::reported`). For a field of an abstract class it is priority 3 or lower, which `-medium` hides.
use super::super::idioms::{Compiled, compiled};
use super::super::nulls::consumed;
use super::super::sequence::runs_at;
use super::super::{Context, fields::field_key, place};
use super::settle::Key;
use super::unset_held::Held;
use super::{Notes, writes};
use crate::engine::finding::Finding;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::{Binding, Receiver, unwrap};
use crate::java::types::model::{Type, flag};
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashSet};
use tree_sitter::Node;

pub const READ: &str = "NP_UNWRITTEN_FIELD";
pub const READ_OPEN: &str = "NP_UNWRITTEN_PUBLIC_OR_PROTECTED_FIELD";

/// The fields the file loads and gives no value itself, with the classes that load them.
fn wanted(context: &Context, notes: &Notes) -> (HashSet<Key>, BTreeSet<String>) {
    let index = context.resolver.index;
    let given: HashSet<&Key> = notes
        .writes
        .iter()
        .filter(|write| write.gives() && !write.null)
        .map(|write| &write.key)
        .collect();
    let mut fields = HashSet::new();
    let mut by = BTreeSet::new();
    for load in notes.writes.iter().filter(|write| !write.store) {
        if given.contains(&load.key) || (fields.contains(&load.key) && by.contains(&load.by)) {
            continue;
        }
        let Some((_, field)) = index.field(&load.key.0, &load.key.1) else {
            continue;
        };
        if field.flags & flag::STATIC == 0 && !matches!(field.kind, Type::Primitive(_)) {
            fields.insert(load.key.clone());
            by.insert(load.by.clone());
        }
    }
    (fields, by)
}

struct Scan<'c, 'a> {
    context: &'c Context<'a>,
    fields: &'c HashSet<Key>,
    /// The field each local variable holds.
    held: Held,
}

impl<'a> Scan<'_, 'a> {
    fn local(&self, node: Node) -> Option<String> {
        let name = self.context.text(node);
        let local =
            node.kind() == "identifier" && matches!(self.context.resolver.binding(node, name), Some(Binding::Local(_)));
        local.then(|| name.to_string())
    }

    fn field(&self, node: Node) -> Option<Key> {
        let mut node = unwrap(node);
        while let Some(value) = match node.kind() {
            "cast_expression" => node.child_by_field_name("value"),
            "assignment_expression" => node.child_by_field_name("right"),
            _ => None,
        } {
            node = unwrap(value);
        }
        if let Some(name) = self.local(node) {
            return self.held.read(node, &name).cloned();
        }
        field_key(self.context, node).filter(|key| self.fields.contains(key))
    }

    fn store(&mut self, node: Node, name: String, value: Option<Node>) {
        let key = value.and_then(|value| self.field(value));
        self.held.store(self.context, node, name, key);
    }

    /// The values the code dereferences there: `node`'s operand, and `node` itself where its use does.
    fn dereferenced(&self, node: Node<'a>) -> [Option<Node<'a>>; 2] {
        let resolver = self.context.resolver;
        let of = |object: Node<'a>| {
            let value = !matches!(resolver.receiver(object), Some(Receiver::Static(_)));
            value.then_some(object)
        };
        let operand = match node.kind() {
            "method_invocation" => node.child_by_field_name("object").and_then(of).filter(|_| {
                let call = resolver.resolve_call(node);
                call.is_none_or(|call| !call.method.is_static)
            }),
            "field_access" => node.child_by_field_name("object").and_then(of),
            "array_access" => node.child_by_field_name("array"),
            _ => None,
        };
        [operand, consumed(self.context, node, false).then_some(node)]
    }

    fn tested(&self, node: Node) -> Option<Key> {
        let locked = parent(node)
            .filter(|above| above.kind() == "parenthesized_expression")
            .and_then(parent)
            .is_some_and(|above| above.kind() == "synchronized_statement");
        if locked {
            return self.field(node);
        }
        if node.kind() == "instanceof_expression" {
            return self.field(node.child_by_field_name("left")?);
        }
        let operator = node.child_by_field_name("operator")?.kind();
        if node.kind() != "binary_expression" || !matches!(operator, "==" | "!=") {
            return None;
        }
        let sides = [node.child_by_field_name("left")?, node.child_by_field_name("right")?];
        let null = sides.iter().position(|side| unwrap(*side).kind() == "null_literal")?;
        self.field(sides[1 - null])
    }

    /// Follows what an instruction stores in a local variable.
    fn follow(&mut self, node: Node) {
        match node.kind() {
            "variable_declarator" | "resource" => {
                if let Some(name) = node.child_by_field_name("name") {
                    let value = node.child_by_field_name("value");
                    self.store(node, self.context.text(name).to_string(), value);
                }
            }
            "assignment_expression" => {
                let plain = children(node).iter().any(|part| part.kind() == "=");
                if let Some(name) = node.child_by_field_name("left").and_then(|left| self.local(left)) {
                    let value = node.child_by_field_name("right").filter(|_| plain);
                    self.store(node, name, value);
                }
            }
            "update_expression" => {
                let operand = named_children(node).into_iter().find_map(|part| self.local(part));
                if let Some(name) = operand {
                    self.store(node, name, None);
                }
            }
            _ => {}
        }
    }

    fn line(&self, node: Node) -> usize {
        node.child_by_field_name("arguments")
            .filter(|_| node.kind() == "method_invocation")
            .map_or_else(
                || writes::line(self.context, node, false),
                |arguments| self.context.line(arguments),
            )
    }
}

/// Where javac puts a node of a constructor: `super(...)` or `this(...)`, then field initializers, then the rest.
fn phase(node: Node) -> u8 {
    let mut current = node;
    while let Some(above) = parent(current) {
        match above.kind() {
            "explicit_constructor_invocation" => return 0,
            "constructor_declaration" => return 2,
            "class_body" | "method_declaration" => return 1,
            _ => current = above,
        }
    }
    1
}

fn in_method<'a>(
    context: &Context<'a>,
    fields: &HashSet<Key>,
    method: &Compiled<'a>,
    found: &mut Vec<(Key, Option<Finding>)>,
) {
    let mut scan = Scan {
        context,
        fields,
        held: Held::default(),
    };
    let mut nodes = method.nodes.clone();
    nodes.sort_by_cached_key(|node| (phase(*node), runs_at(*node), Reverse(node.start_byte())));
    let mut settled: HashSet<Key> = HashSet::new();
    for node in nodes {
        if let Some(key) = scan.tested(node) {
            settled.insert(key);
        }
        let read = scan.dereferenced(node).into_iter().flatten();
        let read: Vec<Key> = read.filter_map(|value| scan.field(value)).collect();
        for key in read
            .into_iter()
            .filter(|key| settled.insert(key.clone()))
            .collect::<Vec<_>>()
        {
            let index = context.resolver.index;
            let open = index
                .field(&key.0, &key.1)
                .is_some_and(|(_, field)| field.flags & (flag::PUBLIC | flag::PROTECTED) != 0);
            let (rule, kind) = if open {
                (READ_OPEN, "unwritten public or protected field")
            } else {
                (READ, "unwritten field")
            };
            let message = format!("Read of {kind} {} in {}", key.1, method.label);
            let place = place::member(context, &key.0, &key.1);
            let arguments = vec![key.1.clone(), method.label.clone()];
            let finding = context.finding_listed(rule, node, scan.line(node), message, place, arguments);
            let finding = finding.map(|finding| Finding {
                priority: Some(2),
                ..finding
            });
            found.push((key, finding));
        }
        scan.follow(node);
    }
}

/// The dereferences of fields the file itself gives no value, for the run to decide on: with no finding for one that
/// is suppressed or not asked for.
pub fn gather<'a>(context: &Context<'a>, notes: &Notes) -> Vec<(Key, Option<Finding>)> {
    let mut found = Vec::new();
    if !context.wants(&[READ, READ_OPEN, super::unset::NULL]) {
        return found;
    }
    let (fields, by) = wanted(context, notes);
    let names: HashSet<&str> = fields.iter().map(|(_, name)| name.as_str()).collect();
    for class in &by {
        let Some(node) = context.classes.get(class) else {
            continue;
        };
        for method in compiled(context, class, *node) {
            let reads = |node: &Node| node.kind() == "identifier" && names.contains(context.text(*node));
            if method.nodes.iter().any(reads) {
                in_method(context, &fields, &method, &mut found);
            }
        }
    }
    found
}
