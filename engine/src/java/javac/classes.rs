//! Numbers for local and anonymous classes (`Outer$1`, `Outer$1Local`), in the order the compiler gives them.
mod callee;

use crate::engine::nodes::sitter::{code_children, each_child};
use crate::engine::source::{SourceFile, children, named_children};
use crate::java::types::scope::TYPE_DECLARATIONS;
use callee::Callee;
use rustc_hash::FxHashMap;
use std::collections::HashMap;
use tree_sitter::Node;

/// Fills `names` with the name of every class written in the file, by node, and `spans` with where each is written.
pub fn number(
    file: &SourceFile,
    package: &str,
    names: &mut FxHashMap<usize, String>,
    spans: &mut FxHashMap<String, (usize, usize)>,
) {
    ClassNamer {
        file,
        counters: HashMap::new(),
        names,
        spans,
    }
    .inside(file.tree.root_node(), package, true);
}

const MEMBER_HOLDERS: &[&str] = &[
    "program",
    "class_body",
    "interface_body",
    "enum_body",
    "enum_body_declarations",
    "annotation_type_body",
];

/// Arguments the compiler looks at only after the plain ones of the same call: their meaning depends on the
/// method that gets chosen.
fn decided_late(file: &SourceFile, argument: Node) -> bool {
    match argument.kind() {
        "lambda_expression" | "parenthesized_expression" | "ternary_expression" | "switch_expression" => true,
        "method_invocation" => argument.child_by_field_name("type_arguments").is_none(),
        "object_creation_expression" => diamond(file, argument),
        _ => false,
    }
}

pub(crate) fn diamond(file: &SourceFile, creation: Node) -> bool {
    let written = creation
        .child_by_field_name("type")
        .filter(|written| written.kind() == "generic_type");
    written.is_some_and(|written| {
        each_child(written).any(|part| {
            part.kind() == "type_arguments" && part.named_child_count() == 0 && file.text_of(part).starts_with('<')
        })
    })
}

fn unwrapped(argument: Node) -> Node {
    let mut inner = argument;
    while inner.kind() == "parenthesized_expression" {
        let Some(held) = named_children(inner)
            .into_iter()
            .find(|part| !part.kind().ends_with("comment"))
        else {
            return inner;
        };
        inner = held;
    }
    inner
}

/// An anonymous class written with `<>`.
fn inferred_class(file: &SourceFile, written: Node) -> bool {
    written.kind() == "object_creation_expression"
        && each_child(written).any(|part| part.kind() == "class_body")
        && diamond(file, written)
}

/// Numbers local and anonymous classes in the order the compiler meets them, which decides `Outer$1`, `Outer$2`.
/// That is source order, except inside a call: its plain arguments, then its receiver, then the arguments in
/// `decided_late`. An anonymous class gets its number between the two argument groups, or after both when it is
/// written with `<>`. `callee` tells which of the late arguments wait for the type arguments of the called method.
struct ClassNamer<'f, 'n> {
    file: &'f SourceFile,
    counters: HashMap<(String, String), u32>,
    names: &'n mut FxHashMap<usize, String>,
    spans: &'n mut FxHashMap<String, (usize, usize)>,
}

impl ClassNamer<'_, '_> {
    fn record(&mut self, node: Node, name: &str) {
        self.names.insert(node.id(), name.to_string());
        self.spans
            .insert(name.to_string(), (node.start_byte(), node.end_byte()));
    }

    fn local(&mut self, enclosing: &str, simple: &str) -> String {
        let count = self
            .counters
            .entry((enclosing.to_string(), simple.to_string()))
            .or_insert(0);
        *count += 1;
        format!("{enclosing}.{count}{simple}")
    }

    fn inside(&mut self, node: Node, enclosing: &str, top: bool) {
        for child in each_child(node) {
            self.visit(node, child, enclosing, top);
        }
    }

    /// An argument that waits for the type arguments of the called method is numbered after the others: first the
    /// lambdas without parameter types, each after the `<>` classes that settle the same type variables, then the
    /// remaining `<>` classes.
    fn arguments(&mut self, list: Node, late: bool, callee: &Callee, enclosing: &str, top: bool) {
        let mut inferred = Vec::new();
        let mut waiting = Vec::new();
        for (position, argument) in code_children(list).into_iter().enumerate() {
            if decided_late(self.file, argument) != late {
                continue;
            }
            let written = unwrapped(argument);
            if let Some(awaited) = callee.awaited(position, argument).filter(|_| late) {
                waiting.push((awaited, argument));
            } else if late && inferred_class(self.file, written) {
                let parts = children(written);
                self.creation_arguments(written, &parts, enclosing, top);
                if callee.infers {
                    inferred.push((position, written, parts));
                } else {
                    self.anonymous(written, &parts, enclosing);
                }
            } else {
                self.visit(list, argument, enclosing, top);
            }
        }
        for (awaited, lambda) in waiting {
            for (_, creation, parts) in inferred.extract_if(.., |(position, ..)| callee.shares(*position, awaited)) {
                self.anonymous(creation, &parts, enclosing);
            }
            self.visit(list, lambda, enclosing, top);
        }
        for (_, creation, parts) in inferred {
            self.anonymous(creation, &parts, enclosing);
        }
    }

    fn creation_arguments(&mut self, creation: Node, parts: &[Node], enclosing: &str, top: bool) {
        let callee = Callee::of(self.file, creation);
        for part in parts
            .iter()
            .filter(|part| !matches!(part.kind(), "argument_list" | "class_body"))
        {
            self.visit(creation, *part, enclosing, top);
        }
        if let Some(list) = parts.iter().find(|part| part.kind() == "argument_list") {
            self.arguments(*list, false, &callee, enclosing, top);
            self.arguments(*list, true, &callee, enclosing, top);
        }
    }

    /// The plain arguments of a call are looked at before its receiver, so in `a.f(x).f(y)` the classes in `y`
    /// come before those in `x`. The arguments in `decided_late` wait until the method is chosen.
    fn invocation(&mut self, call: Node, enclosing: &str, top: bool) {
        let callee = Callee::of(self.file, call);
        let list = call.child_by_field_name("arguments");
        if let Some(list) = list {
            self.arguments(list, false, &callee, enclosing, top);
        }
        for part in children(call)
            .into_iter()
            .filter(|part| list.is_none_or(|list| list.id() != part.id()))
        {
            self.visit(call, part, enclosing, top);
        }
        if let Some(list) = list {
            self.arguments(list, true, &callee, enclosing, top);
        }
    }

    fn anonymous(&mut self, creation: Node, parts: &[Node], enclosing: &str) {
        let name = self.local(enclosing, "");
        self.record(creation, &name);
        for body in parts.iter().filter(|part| part.kind() == "class_body") {
            self.inside(*body, &name, false);
        }
    }

    fn visit(&mut self, holder: Node, child: Node, enclosing: &str, top: bool) {
        let kind = child.kind();
        if TYPE_DECLARATIONS.contains(&kind) {
            let simple = child
                .child_by_field_name("name")
                .map_or_default(|name| self.file.text_of(name));
            let name = if !MEMBER_HOLDERS.contains(&holder.kind()) {
                self.local(enclosing, simple)
            } else if top && enclosing.is_empty() {
                simple.to_string()
            } else {
                format!("{enclosing}.{simple}")
            };
            self.record(child, &name);
            self.inside(child, &name, false);
        } else if inferred_class(self.file, child) {
            let parts = children(child);
            self.creation_arguments(child, &parts, enclosing, top);
            self.anonymous(child, &parts, enclosing);
        } else if matches!(kind, "object_creation_expression" | "enum_constant")
            && each_child(child).any(|part| part.kind() == "class_body")
        {
            let parts = children(child);
            let callee = Callee::of(self.file, child);
            let list = parts.iter().copied().find(|part| part.kind() == "argument_list");
            for part in parts
                .iter()
                .filter(|part| !matches!(part.kind(), "argument_list" | "class_body"))
            {
                self.visit(child, *part, enclosing, top);
            }
            if let Some(list) = list {
                self.arguments(list, false, &callee, enclosing, top);
            }
            self.anonymous(child, &parts, enclosing);
            if let Some(list) = list {
                self.arguments(list, true, &callee, enclosing, top);
            }
        } else if matches!(kind, "object_creation_expression" | "enum_constant") {
            self.creation_arguments(child, &children(child), enclosing, top);
        } else if matches!(kind, "method_invocation" | "explicit_constructor_invocation") {
            self.invocation(child, enclosing, top);
        } else {
            self.inside(child, enclosing, top);
        }
    }
}
