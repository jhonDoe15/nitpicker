//! IC_INIT_CIRCULARITY (InitializationChain), measured on test code: the static initializers of two classes need
//! each other, directly or through others. One needs a class when it runs `new` on it or loads one of its static
//! fields that is not a constant, by the class javac writes into the instruction. A call of a static method counts when
//! the initializer may still store into a static field, of any class, after it. A store, a class literal, a method
//! reference, an anonymous subclass and code in lambdas do not count.
//! One finding, priority 2, for each two classes that reach each other, in the order of their names, on the first
//! line of the first one. The SARIF place is the other.
use super::super::attributes::{loaded, reads};
use super::super::idioms::Compiled;
use super::super::{Context, fields::field_key, names};
use crate::engine::finding::Finding;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::{Binding, Receiver};
use crate::java::types::model::{Type, flag};
use crate::java::types::scope::enclosing_types;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use tree_sitter::Node;

pub const PATTERN: &str = "IC_INIT_CIRCULARITY";
const LOOPS: &[&str] = &[
    "for_statement",
    "enhanced_for_statement",
    "while_statement",
    "do_statement",
];

/// What the static initializer of one class needs, and the finding on its first line, unless it is suppressed.
pub struct Start {
    class: String,
    needs: BTreeSet<String>,
    finding: Option<Finding>,
}

/// The class javac writes into the load of a static field.
fn holder(context: &Context, usage: Node) -> Option<String> {
    let index = context.resolver.index;
    if usage.kind() == "field_access" {
        return match context.resolver.receiver(usage.child_by_field_name("object")?)? {
            Receiver::Static(class) | Receiver::Value(Type::Class(class, _)) => Some(class.clone()),
            Receiver::Value(_) => None,
        };
    }
    let name = context.text(usage);
    if !matches!(context.resolver.binding(usage, name), Some(Binding::Field(..))) {
        return None;
    }
    enclosing_types(context.resolver.scope, usage)
        .into_iter()
        .find(|class| index.field(class, name).is_some())
        .or_else(|| field_key(context, usage).map(|(class, _)| class))
}

/// The class javac writes into the call of a static method.
fn called(context: &Context, node: Node) -> Option<String> {
    let resolver = context.resolver;
    let call = resolver.resolve_call(node).filter(|call| call.method.is_static)?;
    if let Some(object) = node.child_by_field_name("object") {
        return match resolver.receiver(object)? {
            Receiver::Static(class) | Receiver::Value(Type::Class(class, _)) => Some(class.clone()),
            Receiver::Value(_) => None,
        };
    }
    enclosing_types(resolver.scope, node)
        .into_iter()
        .find(|class| resolver.index.is_subtype(class, &call.declaring))
        .or(Some(call.declaring.clone()))
}

/// Where the last store into a static field may run: a store in a loop may run again until the loop ends.
fn last_store(context: &Context, nodes: &[Node]) -> usize {
    let index = context.resolver.index;
    let is_static = |target: Node| {
        field_key(context, target)
            .and_then(|(class, name)| index.field(&class, &name))
            .is_some_and(|(_, field)| field.flags & flag::STATIC != 0)
    };
    let stores = |node: &Node| match node.kind() {
        "enum_constant" => true,
        "variable_declarator" => {
            parent(*node).is_some_and(|holder| matches!(holder.kind(), "field_declaration" | "constant_declaration"))
                && node.child_by_field_name("value").is_some()
                && !node.child_by_field_name("name").is_some_and(|name| {
                    let class = enclosing_types(context.resolver.scope, *node).into_iter().next();
                    class.is_some_and(|class| index.constant_field(&class, context.text(name), &|_| false, true, 0))
                })
        }
        "assignment_expression" => node.child_by_field_name("left").is_some_and(is_static),
        "update_expression" => named_children(*node).into_iter().any(is_static),
        _ => false,
    };
    let ends = |node: Node| {
        let mut end = node.end_byte();
        let mut current = parent(node);
        while let Some(above) = current.filter(|above| above.kind() != "class_body") {
            if LOOPS.contains(&above.kind()) {
                end = above.end_byte();
            }
            current = parent(above);
        }
        end
    };
    nodes
        .iter()
        .filter(|node| stores(node))
        .map(|node| ends(*node))
        .max()
        .unwrap_or(0)
}

fn needed(context: &Context, node: Node, last_store: usize) -> Option<String> {
    match node.kind() {
        "method_invocation" if node.end_byte() <= last_store => called(context, node),
        "object_creation_expression" => {
            if children(node).iter().any(|part| part.kind() == "class_body") {
                return None;
            }
            let made = context.resolver.type_node(node.child_by_field_name("type")?)?;
            Some(made.erased().name())
        }
        "identifier" | "field_access" if loaded(node) && reads(node) => {
            let (declaring, name) = field_key(context, node)?;
            let index = context.resolver.index;
            let (_, field) = index.field(&declaring, &name)?;
            if field.flags & flag::STATIC == 0 || index.constant_field(&declaring, &name, &|_| false, true, 0) {
                return None;
            }
            holder(context, node)
        }
        _ => None,
    }
}

pub fn gather(context: &Context, own: &str, class: Node, line: usize, methods: &[Compiled]) -> Option<Start> {
    let initializer = methods
        .iter()
        .find(|method| method.label.contains(".<static initializer for "))?;
    let last_store = last_store(context, &initializer.nodes);
    let needs: BTreeSet<String> = initializer
        .nodes
        .iter()
        .filter_map(|node| needed(context, *node, last_store))
        .filter(|class| class != own && context.project.sources.contains_key(class))
        .map(|class| names::binary(context, &class))
        .collect();
    let binary = names::binary(context, own);
    let finding = context.finding_listed(PATTERN, class, line, String::new(), String::new(), Vec::new());
    (!needs.is_empty()).then_some(Start {
        class: binary,
        needs,
        finding,
    })
}

#[derive(Default)]
pub struct Circles {
    starts: Mutex<Vec<Start>>,
}

impl Circles {
    pub fn note(&self, starts: Vec<Start>) {
        if !starts.is_empty() {
            self.starts.lock().expect("starts").extend(starts);
        }
    }

    pub fn settle(&self, out: &mut Vec<Finding>) {
        let starts = self.starts.lock().expect("starts");
        let known: BTreeMap<&str, &Start> = starts.iter().map(|start| (start.class.as_str(), start)).collect();
        let reached: BTreeMap<&str, BTreeSet<&str>> =
            known.keys().map(|class| (*class, reach(&known, class))).collect();
        for (class, others) in &reached {
            let Some(finding) = &known[class].finding else { continue };
            for other in others.range::<str, _>((std::ops::Bound::Excluded(*class), std::ops::Bound::Unbounded)) {
                if !reached.get(other).is_some_and(|back| back.contains(class)) {
                    continue;
                }
                out.push(Finding {
                    message: format!("Initialization circularity between {class} and {other}"),
                    arguments: Some(vec![class.to_string(), other.to_string()]),
                    priority: Some(2),
                    symbol: Some(format!("type:{other}")),
                    ..finding.clone()
                });
            }
        }
    }
}

/// The classes that start when `class` does, through any number of static initializers.
fn reach<'s>(known: &BTreeMap<&'s str, &'s Start>, class: &str) -> BTreeSet<&'s str> {
    let mut found = BTreeSet::new();
    let mut pending = vec![class];
    while let Some(next) = pending.pop() {
        let Some((_, start)) = known.get_key_value(next) else {
            continue;
        };
        for need in &start.needs {
            if found.insert(need.as_str()) {
                pending.push(need);
            }
        }
    }
    found
}
