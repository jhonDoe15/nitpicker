//! Error Prone's `FindIdentifiers.findAllIdents`, by name: the variables visible at a node, as `VariableNamer` sees them.
use super::Context;
use super::idents_found::{Kind, Var, add_fields, add_locals, names_of, static_imports};
use super::shape::is_class;
use crate::engine::source::{children, named_children, parent};
use crate::java::helpers::{declarators, has_modifier};
use std::collections::HashSet;
use tree_sitter::Node;

/// Kinds javac has no tree for: the walk passes through them.
const TRANSPARENT: [&str; 11] = [
    "argument_list",
    "formal_parameters",
    "resource_specification",
    "catch_formal_parameter",
    "finally_clause",
    "dimensions_expr",
    "class_body",
    "enum_body",
    "interface_body",
    "annotation_type_body",
    "enum_body_declarations",
];

fn up(node: Node) -> Option<Node> {
    let mut current = parent(node)?;
    while TRANSPARENT.contains(&current.kind()) {
        current = parent(current)?;
    }
    Some(current)
}

fn is_expression(node: Node) -> bool {
    let kind = node.kind();
    if kind == "switch_expression" {
        return !super::reach::is_statement_switch(node);
    }
    kind.ends_with("_expression")
        || matches!(
            kind,
            "method_invocation"
                | "field_access"
                | "array_access"
                | "method_reference"
                | "identifier"
                | "this"
                | "array_initializer"
        )
}

pub(super) fn class_body(node: Node) -> Option<Node> {
    children(node).into_iter().find(|part| {
        matches!(
            part.kind(),
            "class_body" | "enum_body" | "interface_body" | "annotation_type_body"
        )
    })
}

pub(super) fn is_class_tree(node: Node) -> bool {
    is_class(node) || (node.kind() == "object_creation_expression" && class_body(node).is_some())
}

/// The binding variables a condition introduces when it is true (or false, when negated).
fn bindings(context: &Context, condition: Node, negated: bool, out: &mut Vec<Var>) {
    match condition.kind() {
        "instanceof_expression" if !negated => {
            if let Some(name) = condition.child_by_field_name("name") {
                out.push(Var::local(context, name, condition));
            }
            if let Some(pattern) = condition.child_by_field_name("pattern") {
                record_bindings(context, pattern, out);
            }
        }
        "parenthesized_expression" => {
            if let Some(inner) = named_children(condition)
                .into_iter()
                .find(|part| !part.kind().ends_with("comment"))
            {
                bindings(context, inner, negated, out);
            }
        }
        "unary_expression"
            if condition
                .child_by_field_name("operator")
                .is_some_and(|operator| context.text(operator) == "!") =>
        {
            if let Some(operand) = condition.child_by_field_name("operand") {
                bindings(context, operand, !negated, out);
            }
        }
        "binary_expression" => {
            let operator = condition
                .child_by_field_name("operator")
                .map_or("", |operator| context.text(operator));
            if (operator == "&&" && !negated) || (operator == "||" && negated) {
                for side in ["left", "right"] {
                    if let Some(operand) = condition.child_by_field_name(side) {
                        bindings(context, operand, negated, out);
                    }
                }
            }
        }
        _ => {}
    }
}

fn record_bindings(context: &Context, pattern: Node, out: &mut Vec<Var>) {
    for part in named_children(pattern) {
        match part.kind() {
            "record_pattern_body" | "record_pattern" => record_bindings(context, part, out),
            "record_pattern_component" => {
                if let Some(nested) = named_children(part)
                    .into_iter()
                    .find(|inner| inner.kind() == "record_pattern")
                {
                    record_bindings(context, nested, out);
                } else if let Some(name) = named_children(part)
                    .into_iter()
                    .rfind(|inner| inner.kind() == "identifier")
                {
                    out.push(Var::local(context, name, part));
                }
            }
            _ => {}
        }
    }
}

/// JLS 8.3.1 static context, as Error Prone's `inStaticContext` walks it.
fn in_static_context(node: Node) -> bool {
    let mut prev = node;
    let mut current = up(node);
    while let Some(at) = current {
        match at.kind() {
            "method_declaration" => return has_modifier(at, "static"),
            "constructor_declaration" | "compact_constructor_declaration" => return false,
            "static_initializer" => return true,
            "field_declaration" | "constant_declaration" => {
                let is_static = at.kind() == "constant_declaration"
                    || has_modifier(at, "static")
                    || parent(at).is_some_and(|body| body.kind() == "interface_body");
                return is_static
                    && declarators(at).into_iter().any(|declarator| {
                        declarator
                            .child_by_field_name("value")
                            .is_some_and(|value| value.id() == prev.id())
                    });
            }
            "explicit_constructor_invocation" => return true,
            _ => {}
        }
        prev = at;
        current = up(at);
    }
    false
}

fn static_symbol(context: &Context, node: Node) -> bool {
    match node.kind() {
        "method_invocation" => context
            .resolver
            .resolve_call(node)
            .is_some_and(|resolved| resolved.method.is_static),
        "method_declaration" => has_modifier(node, "static"),
        "field_declaration" | "constant_declaration" => {
            node.kind() == "constant_declaration"
                || has_modifier(node, "static")
                || parent(node).is_some_and(|body| body.kind() == "interface_body")
        }
        _ if is_class(node) => {
            has_modifier(node, "static")
                || (parent(node).is_some_and(|up| up.kind() != "program")
                    && (node.kind() != "class_declaration"
                        || parent(node)
                            .is_some_and(|up| matches!(up.kind(), "interface_body" | "annotation_type_body"))))
        }
        _ => false,
    }
}

fn visible(context: &Context, leaf: Node, var: &Var, classes: &[String]) -> bool {
    match &var.kind {
        Kind::Always => true,
        Kind::Local(owner) => {
            let Some(owner) = owner else { return true };
            let mut current = up(leaf);
            while let Some(at) = current {
                if at.id() == *owner {
                    return true;
                }
                let crosses = at.kind() == "lambda_expression"
                    || (at.kind() == "object_creation_expression" && class_body(at).is_some())
                    || (at.kind() == "class_declaration"
                        && parent(at).is_some_and(|up| matches!(up.kind(), "block" | "constructor_body")));
                if crosses {
                    let reaches = std::iter::successors(up(at), |each| up(*each)).any(|each| each.id() == *owner);
                    return !reaches || var.final_local;
                }
                current = up(at);
            }
            true
        }
        Kind::Field {
            owner,
            is_static,
            is_private,
            public_or_protected,
            package,
        } => {
            if !is_static {
                if in_static_context(leaf) {
                    return false;
                }
                let mut current = up(leaf);
                while let Some(at) = current {
                    if is_class_tree(at) && context.resolver.scope.names.get(&at.id()) == Some(owner) {
                        break;
                    }
                    if static_symbol(context, at) {
                        let reaches = std::iter::successors(up(at), |each| up(*each)).any(|each| {
                            is_class_tree(each) && context.resolver.scope.names.get(&each.id()) == Some(owner)
                        });
                        if reaches {
                            return false;
                        }
                        break;
                    }
                    current = up(at);
                }
            }
            if classes.contains(owner) {
                return true;
            }
            if *package == context.resolver.scope.package {
                return !is_private;
            }
            *public_or_protected
        }
    }
}

/// The names of the variables visible at the node.
pub fn all_idents(context: &Context, leaf: Node) -> HashSet<String> {
    let mut seen = Seen {
        context,
        found: Vec::new(),
        classes: Vec::new(),
    };
    seen.add_earlier_operands(leaf);
    let mut prev = leaf;
    let mut current = up(leaf);
    while let Some(at) = current {
        seen.add_from(at, prev);
        prev = at;
        current = up(at);
    }
    let classes = seen.classes;
    seen.found
        .into_iter()
        .filter(|var| visible(context, leaf, var, &classes))
        .map(|var| var.name)
        .collect()
}

fn is_field(holder: Node, field: &str, part: Node) -> bool {
    holder.child_by_field_name(field) == Some(part)
}

/// The variables seen on the way up from a node, and the classes around it.
struct Seen<'c> {
    context: &'c Context<'c>,
    found: Vec<Var>,
    classes: Vec<String>,
}

impl Seen<'_> {
    fn bind(&mut self, condition: Node, negated: bool) {
        bindings(self.context, condition, negated, &mut self.found);
    }

    fn add_locals(&mut self, declaration: Node) {
        add_locals(self.context, declaration, &mut self.found);
    }

    fn add_constants(&mut self, declaration: Node) {
        for name in names_of(declaration) {
            self.found.push(Var {
                name: self.context.text(name).to_string(),
                kind: Kind::Always,
                final_local: true,
            });
        }
    }

    /// The pattern variables of the operands before the node in the `&&` and `||` expressions around it.
    fn add_earlier_operands(&mut self, leaf: Node) {
        let mut prev = leaf;
        let mut current = up(leaf);
        while let Some(at) = current {
            if at.kind() == "binary_expression" && is_field(at, "right", prev) {
                let operator = at.child_by_field_name("operator").map(|found| self.context.text(found));
                let left = at.child_by_field_name("left");
                if let (Some(operator @ ("&&" | "||")), Some(left)) = (operator, left) {
                    self.bind(left, operator == "||");
                }
            } else if !is_expression(at) {
                return;
            }
            prev = at;
            current = up(at);
        }
    }

    /// The variables that `at` lets its part `prev` see.
    fn add_from(&mut self, at: Node, prev: Node) {
        match at.kind() {
            "block" | "constructor_body" => {
                let statements = named_children(at).into_iter();
                for statement in statements.take_while(|statement| *statement != prev) {
                    self.add_statement(statement);
                }
            }
            "lambda_expression" => self.add_lambda_parameters(at),
            "method_declaration" | "constructor_declaration" => {
                for parameter in at.child_by_field_name("parameters").map_or_default(named_children) {
                    self.add_locals(parameter);
                }
            }
            "catch_clause" => {
                let mut parts = children(at).into_iter();
                if let Some(parameter) = parts.find(|part| part.kind() == "catch_formal_parameter") {
                    self.add_constants(parameter);
                }
            }
            "for_statement" => {
                let parts = named_children(at).into_iter();
                for part in parts.filter(|part| part.kind() == "local_variable_declaration") {
                    self.add_locals(part);
                }
            }
            "enhanced_for_statement" => self.add_locals(at),
            "try_with_resources_statement" => self.add_resources(at, prev),
            "if_statement" | "ternary_expression" => self.add_condition(at, prev),
            "program" => static_imports(self.context, at, &mut self.found),
            _ if is_class(at)
                || (is_class_tree(at) && parent(prev).is_some_and(|body| body.kind() == "class_body")) =>
            {
                self.classes
                    .extend(self.context.resolver.scope.names.get(&at.id()).cloned());
                add_fields(self.context, at, prev, &mut self.found);
            }
            _ => {}
        }
    }

    /// What a statement leaves for those after it: its variables, or the patterns of a condition that did not hold.
    fn add_statement(&mut self, statement: Node) {
        if statement.kind() == "local_variable_declaration" {
            self.add_locals(statement);
        }
        let never_ends = |then| !super::reach::can_complete_normally(self.context, then);
        if statement.kind() == "if_statement"
            && statement.child_by_field_name("consequence").is_some_and(never_ends)
            && let Some(condition) = statement.child_by_field_name("condition")
        {
            self.bind(condition, true);
        }
    }

    fn add_lambda_parameters(&mut self, lambda: Node) {
        let Some(parameters) = lambda.child_by_field_name("parameters") else {
            return;
        };
        let listed = if parameters.kind() == "identifier" {
            vec![parameters]
        } else {
            named_children(parameters)
        };
        for parameter in listed {
            if parameter.kind() == "identifier" {
                self.found.push(Var::local(self.context, parameter, lambda));
            } else {
                self.add_locals(parameter);
            }
        }
    }

    /// A resource sees those before it, the block sees all.
    fn add_resources(&mut self, at: Node, prev: Node) {
        let resources = at.child_by_field_name("resources").map_or_default(named_children);
        if resources.contains(&prev) || is_field(at, "body", prev) {
            let earlier = resources.into_iter().take_while(|resource| *resource != prev);
            for resource in earlier.filter(|resource| resource.kind() == "resource") {
                self.add_constants(resource);
            }
        }
    }

    fn add_condition(&mut self, at: Node, prev: Node) {
        let Some(condition) = at.child_by_field_name("condition") else {
            return;
        };
        if is_field(at, "consequence", prev) {
            self.bind(condition, false);
        }
        if is_field(at, "alternative", prev) {
            self.bind(condition, true);
        }
    }
}
