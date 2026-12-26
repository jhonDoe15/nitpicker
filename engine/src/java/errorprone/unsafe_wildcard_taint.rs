//! Where a type with an unsafe `? super` argument can reach in a file, for UnsafeWildcard's sites whose type the engine
//! does not work out as javac does (inferred type arguments, a parameter of a method elsewhere, a standalone `?:`). Such
//! a type comes from a declaration (`types::wildcard_names`): a member or class named in the run's list, a variable of
//! the file whose type writes an unsafe argument or names such a class, or one whose type is inferred from such a
//! statement. The unit is the outermost statement of a body, or a field or an enum constant, with the lambdas and
//! classes inside it; a unit that spells none of these, inside no class that inherits such a type and no method that
//! returns one, cannot meet one.
use super::Context;
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::Up;
use crate::engine::source::{children, parent, walk};
use crate::java::types::scope::{Resolver, TYPE_DECLARATIONS, enclosing_types};
use crate::java::types::super_wildcards::{WrittenSafety, super_wildcard};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub struct Taint<'c> {
    context: &'c Context<'c>,
    names: HashSet<String>,
    classes: &'c HashSet<String>,
    /// Start bytes of the unsafe `? super` wildcards the file writes.
    wildcards: Vec<(usize, usize)>,
    units: RefCell<HashMap<usize, bool>>,
}

const BODIES: &[&str] = &[
    "method_declaration",
    "constructor_declaration",
    "compact_constructor_declaration",
    "static_initializer",
    "class_body",
    "enum_body",
];
const TYPED: &[&str] = &[
    "local_variable_declaration",
    "field_declaration",
    "constant_declaration",
    "formal_parameter",
    "spread_parameter",
    "catch_formal_parameter",
    "enhanced_for_statement",
    "resource",
    "type_pattern",
    "record_pattern",
];

/// The outermost statement, field or enum constant a node is part of; the node itself outside any.
pub fn unit(node: Node) -> Node {
    let mut found = node;
    let mut inner = node;
    let mut current = parent(node);
    while let Some(holder) = current {
        let in_body = matches!(holder.kind(), "block" | "constructor_body")
            && parent(holder).is_some_and(|member| BODIES.contains(&member.kind()));
        if in_body
            || matches!(
                inner.kind(),
                "field_declaration" | "constant_declaration" | "enum_constant"
            )
        {
            found = inner;
        }
        inner = holder;
        current = parent(holder);
    }
    found
}

impl<'c> Taint<'c> {
    pub fn new(
        context: &'c Context<'c>,
        safety: &WrittenSafety,
        run: &HashSet<String>,
        classes: &'c HashSet<String>,
    ) -> Taint<'c> {
        let file = context.file;
        let resolver = Resolver::new(context.resolver.index, file, context.resolver.scope);
        let mut wildcards = Vec::new();
        walk(file.tree.root_node(), |node| {
            if super_wildcard(node) && !safety.safe(&resolver, node) {
                wildcards.push((node.start_byte(), node.end_byte()));
            }
        });
        let mut taint = Taint {
            context,
            names: run.clone(),
            classes,
            wildcards,
            units: RefCell::new(HashMap::new()),
        };
        taint.spread();
        taint
    }

    /// Adds the file's variables declared with such a type, or inferred from a unit that meets one, until none is
    /// added.
    fn spread(&mut self) {
        let file = self.context.file;
        let mut declared: Vec<(Node, Vec<String>)> = Vec::new();
        walk(file.tree.root_node(), |node| {
            if TYPED.contains(&node.tag()) || matches!(node.tag(), "lambda_expression") {
                declared.push((node, declared_names(file, node)));
            }
        });
        loop {
            let before = self.names.len();
            for (node, names) in &declared {
                if names.iter().all(|name| self.names.contains(name)) {
                    continue;
                }
                let written = node
                    .child_by_field_name("type")
                    .filter(|kind| file.text_of(*kind) != "var");
                let tainted = match written {
                    Some(kind) if node.kind() != "lambda_expression" => self.mentions(kind),
                    _ => self.mentions(*node) || self.mentions(unit(*node)),
                };
                if tainted {
                    self.names.extend(names.iter().cloned());
                    self.units.borrow_mut().clear();
                }
            }
            if self.names.len() == before {
                return;
            }
        }
    }

    /// Whether a node spells a tainted name or writes an unsafe wildcard.
    pub fn mentions(&self, node: Node) -> bool {
        let (start, end) = (node.start_byte(), node.end_byte());
        if self.wildcards.iter().any(|(from, to)| *from >= start && *to <= end) {
            return true;
        }
        let mut found = false;
        walk(node, |part| {
            found |= matches!(part.tag(), "identifier" | "type_identifier")
                && self.names.contains(self.context.file.text_of(part));
        });
        found
    }

    /// Whether a class of the file sits below a class the run lists, or is one.
    fn inherits_listed(&self, at: Node) -> bool {
        let index = self.context.resolver.index;
        enclosing_types(self.context.resolver.scope, at).iter().any(|class| {
            index
                .lineage(class)
                .iter()
                .any(|ancestor| self.classes.contains(ancestor))
        })
    }

    /// Whether the header of the class around a node, or the return type of the method around it, meets such a type.
    fn around(&self, at: Node) -> bool {
        let method = crate::engine::source::ancestor(at, &["method_declaration"]);
        if method
            .and_then(|method| method.child_by_field_name("type"))
            .is_some_and(|kind| self.mentions(kind))
        {
            return true;
        }
        let Some(class) = crate::engine::source::ancestor(at, TYPE_DECLARATIONS) else {
            return false;
        };
        children(class)
            .into_iter()
            .filter(|part| !part.kind().ends_with("body"))
            .any(|part| self.mentions(part))
    }

    /// Whether the unit of a node can meet a type with an unsafe `? super` argument.
    pub fn tainted(&self, node: Node) -> bool {
        let unit = unit(node);
        if let Some(known) = self.units.borrow().get(&unit.id()) {
            return *known;
        }
        let found = self.mentions(unit) || self.inherits_listed(unit) || self.around(unit);
        self.units.borrow_mut().insert(unit.id(), found);
        found
    }
}

/// The names a declaration introduces; a lambda's are its parameters.
fn declared_names(file: &crate::engine::source::SourceFile, node: Node) -> Vec<String> {
    let mut names = Vec::new();
    let mut add = |name: Option<Node>| names.extend(name.map(|name| file.text_of(name).to_string()));
    match node.kind() {
        "local_variable_declaration" | "field_declaration" | "constant_declaration" => {
            for declarator in children(node)
                .into_iter()
                .filter(|part| part.kind() == "variable_declarator")
            {
                add(declarator.child_by_field_name("name"));
            }
        }
        "lambda_expression" => {
            if let Some(parameters) = node.child_by_field_name("parameters") {
                walk(parameters, |part| {
                    if part.kind() == "identifier" {
                        names.push(file.text_of(part).to_string());
                    }
                });
            }
        }
        "spread_parameter" => {
            let declarator = children(node)
                .into_iter()
                .find(|part| part.kind() == "variable_declarator");
            add(declarator.and_then(|declarator| declarator.child_by_field_name("name")));
        }
        "type_pattern" | "record_pattern" => walk(node, |part| {
            if part.kind() == "identifier" && part.up().is_some_and(|holder| holder.kind() != "scoped_identifier") {
                names.push(file.text_of(part).to_string());
            }
        }),
        _ => add(node.child_by_field_name("name")),
    }
    names
}
