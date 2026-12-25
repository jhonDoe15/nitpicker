//! The type a `null` is checked against by UnsafeWildcard: the declared type of the variable it initializes or is
//! assigned to, the cast type, the return type of the method or lambda, the type of the `?:` it is a branch of (the
//! place's type when the `?:` stands where a type is asked for), or the parameter it is passed to. The engine works it
//! out where the source writes it: a declaration of this file, a method of a class around the call, a constructor of a
//! class of this file. Elsewhere the answer is `Unknown`, which the taint of the place settles.
use super::Context;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::model::Type;
use crate::java::types::scope::{Resolver, TYPE_DECLARATIONS, enclosing_types};
use std::collections::HashMap;
use tree_sitter::Node;

pub enum Target<'t> {
    /// The type, with the written nodes javac prints it from (their annotations are printed too).
    Known(Type, Vec<Node<'t>>),
    /// An intersection cast: each bound is walked with the header `bound `.
    Bounds(Vec<Type>, Vec<Node<'t>>),
    Unknown,
    /// No check looks at this place.
    Unchecked,
}

pub struct Targets<'c> {
    pub context: &'c Context<'c>,
    pub printing: Resolver<'c>,
    pub classes: &'c super::unsafe_wildcard_world::Classes<'c>,
}

/// Whether an expression has the null type: `null`, in parentheses, or a `?:` of two such.
pub fn null_typed(node: Node) -> bool {
    match node.kind() {
        "null_literal" => true,
        "parenthesized_expression" => node.named_child(0).is_some_and(null_typed),
        "ternary_expression" => [
            node.child_by_field_name("consequence"),
            node.child_by_field_name("alternative"),
        ]
        .into_iter()
        .all(|branch| branch.is_some_and(null_typed)),
        _ => false,
    }
}

/// The node an expression is reported on and checked from: the outermost parentheses and null-typed `?:` around it.
pub fn outermost(node: Node) -> Node {
    let mut expression = node;
    while let Some(holder) = parent(expression) {
        let wraps = holder.kind() == "parenthesized_expression"
            || (holder.kind() == "ternary_expression" && null_typed(holder));
        if !wraps {
            break;
        }
        expression = holder;
    }
    expression
}

fn declared_in<'t>(
    class: Node<'t>,
    name: &str,
    file: &crate::engine::source::SourceFile,
) -> Option<(Node<'t>, Option<Node<'t>>)> {
    let body = class.child_by_field_name("body")?;
    for member in children(body) {
        if matches!(member.kind(), "field_declaration" | "constant_declaration") {
            for declarator in children(member)
                .into_iter()
                .filter(|part| part.kind() == "variable_declarator")
            {
                if declarator
                    .child_by_field_name("name")
                    .is_some_and(|written| file.text_of(written) == name)
                {
                    return Some((member, Some(declarator)));
                }
            }
        }
    }
    let components = (class.kind() == "record_declaration")
        .then(|| class.child_by_field_name("parameters"))
        .flatten();
    named_children(components?)
        .into_iter()
        .find(|part| {
            part.child_by_field_name("name")
                .is_some_and(|written| file.text_of(written) == name)
        })
        .map(|part| (part, None))
}

impl<'c> Targets<'c> {
    fn known(&self, declaration: Node<'c>, declarator: Option<Node<'c>>) -> Target<'c> {
        let written = declaration.child_by_field_name("type");
        if written.is_none_or(|kind| self.context.file.text_of(kind) == "var") {
            return Target::Unknown;
        }
        match self.printing.generic_declared_type(declaration, declarator) {
            Some(kind) => Target::Known(kind, heads(declaration)),
            None => Target::Unknown,
        }
    }

    /// The local variable or parameter a simple name stands for, searched from its use up to the class around it.
    fn local(&self, usage: Node<'c>, name: &str) -> Option<Target<'c>> {
        let file = self.context.file;
        let named = |node: Node| {
            node.child_by_field_name("name")
                .is_some_and(|written| file.text_of(written) == name)
        };
        let mut inner = usage;
        let mut current = parent(usage);
        while let Some(node) = current {
            match node.kind() {
                "block" | "constructor_body" | "switch_block_statement_group" => {
                    for statement in children(node)
                        .into_iter()
                        .take_while(|statement| statement.start_byte() < inner.start_byte())
                    {
                        let mut bound = false;
                        crate::engine::source::walk(statement, |part| {
                            bound |= matches!(part.kind(), "type_pattern" | "record_pattern")
                                && named_children(part)
                                    .iter()
                                    .any(|binding| binding.kind() == "identifier" && file.text_of(*binding) == name);
                        });
                        if bound {
                            return Some(Target::Unknown);
                        }
                        if statement.kind() == "local_variable_declaration" {
                            if let Some(declarator) = children(statement)
                                .into_iter()
                                .find(|part| part.kind() == "variable_declarator" && named(*part))
                            {
                                return Some(self.known(statement, Some(declarator)));
                            }
                        }
                    }
                }
                "for_statement" => {
                    let init = node
                        .child_by_field_name("init")
                        .filter(|init| init.kind() == "local_variable_declaration");
                    if let Some((init, declarator)) = init.and_then(|init| {
                        children(init)
                            .into_iter()
                            .find(|part| named(*part))
                            .map(|found| (init, found))
                    }) {
                        return Some(self.known(init, Some(declarator)));
                    }
                }
                "enhanced_for_statement"
                | "catch_clause"
                | "try_with_resources_statement"
                | "lambda_expression"
                | "switch_rule"
                | "instanceof_expression" => {
                    let mut found = false;
                    crate::engine::source::walk(node, |part| {
                        found |= part.kind() == "identifier"
                            && file.text_of(part) == name
                            && part.start_byte() < usage.start_byte()
                    });
                    if found {
                        return Some(Target::Unknown);
                    }
                }
                "method_declaration" | "constructor_declaration" => {
                    let parameters = node
                        .child_by_field_name("parameters")
                        .map(named_children)
                        .unwrap_or_default();
                    if let Some(parameter) = parameters
                        .into_iter()
                        .find(|parameter| parameter.kind() == "formal_parameter" && named(*parameter))
                    {
                        return Some(self.known(parameter, None));
                    }
                    let mut spread = false;
                    crate::engine::source::walk(node.child_by_field_name("parameters")?, |part| {
                        spread |= part.kind() == "identifier" && file.text_of(part) == name
                    });
                    return spread.then_some(Target::Unknown);
                }
                "compact_constructor_declaration" | "class_body" | "interface_body" | "enum_body" | "program" => {
                    return None;
                }
                _ => {}
            }
            inner = node;
            current = parent(node);
        }
        None
    }

    /// The field a name stands for in the classes around a place, when one of them declares it before any inherits it.
    fn field(&self, at: Node<'c>, name: &str, innermost: bool) -> Target<'c> {
        let index = self.context.resolver.index;
        let scope = self.context.resolver.scope;
        let mut current = parent(at);
        while let Some(node) = current {
            if node.kind() == "object_creation_expression"
                && children(node).iter().any(|part| part.kind() == "class_body")
            {
                return Target::Unknown;
            }
            if TYPE_DECLARATIONS.contains(&node.kind()) {
                if let Some((declaration, declarator)) = declared_in(node, name, self.context.file) {
                    return if declarator.is_some() {
                        self.known(declaration, declarator)
                    } else {
                        self.known(declaration, None)
                    };
                }
                let Some(class) = scope.names.get(&node.id()) else {
                    return Target::Unknown;
                };
                let inherited = index.lineage(class).iter().skip(1).any(|ancestor| {
                    index
                        .get(ancestor)
                        .is_none_or(|info| info.fields.iter().any(|field| field.name == name))
                });
                if inherited || innermost {
                    return Target::Unknown;
                }
            }
            current = parent(node);
        }
        Target::Unknown
    }

    fn assigned(&self, left: Node<'c>) -> Target<'c> {
        let file = self.context.file;
        match left.kind() {
            "identifier" => {
                let name = file.text_of(left);
                self.local(left, name).unwrap_or_else(|| self.field(left, name, false))
            }
            "field_access"
                if left
                    .child_by_field_name("object")
                    .is_some_and(|object| object.kind() == "this") =>
            {
                let Some(name) = left.child_by_field_name("field") else {
                    return Target::Unknown;
                };
                self.field(left, file.text_of(name), true)
            }
            _ => Target::Unknown,
        }
    }

    /// The function type's result of the lambda, from the type its place writes.
    fn lambda(&self, lambda: Node<'c>) -> Target<'c> {
        let place = outermost(lambda);
        let target = match self.place(place) {
            Target::Known(kind, nodes) => (kind, nodes),
            _ => return Target::Unknown,
        };
        let index = self.context.resolver.index;
        let Type::Class(name, arguments) = &target.0 else {
            return Target::Unknown;
        };
        let Some((declaring, method)) = index.functional_method(name) else {
            return Target::Unknown;
        };
        let mut plain = Vec::new();
        for argument in arguments {
            plain.push(match argument {
                Type::Bounded(_, bound) => (**bound).clone(),
                Type::Wildcard => return Target::Unknown,
                other => other.clone(),
            });
        }
        if !method.type_parameters.is_empty() {
            return Target::Unknown;
        }
        let Some(returned) = self.classes.method_return(&declaring.name, method) else {
            return Target::Unknown;
        };
        let map: HashMap<String, Type> = index.interface_map(&Type::Class(name.clone(), plain), &declaring.name);
        Target::Known(returned.substitute(&map), target.1)
    }

    /// The type a place asks of the expression standing in it.
    pub fn place(&self, expression: Node<'c>) -> Target<'c> {
        let Some(holder) = parent(expression) else {
            return Target::Unchecked;
        };
        let file = self.context.file;
        match holder.kind() {
            "variable_declarator" if holder.child_by_field_name("value") == Some(expression) => match parent(holder) {
                Some(declaration) => self.known(declaration, Some(holder)),
                None => Target::Unknown,
            },
            "resource" if holder.child_by_field_name("value") == Some(expression) => self.known(holder, None),
            "assignment_expression" if holder.child_by_field_name("right") == Some(expression) => {
                let plain = holder
                    .child_by_field_name("operator")
                    .is_some_and(|operator| file.text_of(operator) == "=");
                match holder.child_by_field_name("left") {
                    Some(left) if plain => self.assigned(left),
                    _ => Target::Unchecked,
                }
            }
            "return_statement" => match crate::engine::source::ancestor(
                holder,
                &[
                    "lambda_expression",
                    "method_declaration",
                    "class_body",
                    "constructor_declaration",
                ],
            ) {
                Some(method) if method.kind() == "method_declaration" => {
                    match self.printing.generic_declared_type(method, None) {
                        Some(kind) => Target::Known(kind, heads(method)),
                        None => Target::Unknown,
                    }
                }
                Some(lambda) if lambda.kind() == "lambda_expression" => self.lambda(lambda),
                _ => Target::Unchecked,
            },
            "lambda_expression" if holder.child_by_field_name("body") == Some(expression) => self.lambda(holder),
            "cast_expression" if holder.child_by_field_name("value") == Some(expression) => {
                let mut cursor = holder.walk();
                let written: Vec<Node> = holder.children_by_field_name("type", &mut cursor).collect();
                let types: Option<Vec<Type>> = written
                    .iter()
                    .map(|kind| self.printing.generic_type_node(*kind))
                    .collect();
                match (types, written.len()) {
                    (Some(mut types), 1) => Target::Known(types.remove(0), written),
                    (Some(types), _) => Target::Bounds(types, written),
                    (None, _) => Target::Unknown,
                }
            }
            "ternary_expression" if holder.child_by_field_name("condition") != Some(expression) => {
                let conditional = outermost(holder);
                let poly = parent(conditional).is_some_and(|around| {
                    matches!(
                        around.kind(),
                        "variable_declarator"
                            | "return_statement"
                            | "argument_list"
                            | "lambda_expression"
                            | "ternary_expression"
                            | "resource"
                    ) || (around.kind() == "assignment_expression"
                        && around.child_by_field_name("right") == Some(conditional))
                });
                if poly { self.place(conditional) } else { Target::Unknown }
            }
            "argument_list" => self.argument(holder, expression),
            _ => Target::Unchecked,
        }
    }

    /// The parameter a `null` argument is passed to, for a method of a class around the call or a constructor of a
    /// class of this file, called without inference.
    fn argument(&self, list: Node<'c>, argument: Node<'c>) -> Target<'c> {
        let Some(call) = parent(list) else {
            return Target::Unknown;
        };
        let position = named_children(list)
            .into_iter()
            .filter(|part| !part.kind().ends_with("comment"))
            .position(|part| part == argument)
            .unwrap_or(0);
        if super::unsafe_wildcard_params::without_lower_bound(self, call, position) {
            return Target::Unchecked;
        }
        let scope = self.context.resolver.scope;
        let (class, name, arguments) = match call.kind() {
            "method_invocation" => {
                let receiver = call.child_by_field_name("object");
                if receiver.is_some_and(|object| object.kind() != "this")
                    || call.child_by_field_name("type_arguments").is_some()
                {
                    return Target::Unknown;
                }
                let Some(resolved) = self.context.resolver.resolve_call(call) else {
                    return Target::Unknown;
                };
                if !resolved.method.type_parameters.is_empty()
                    || !enclosing_types(scope, call).contains(&resolved.declaring)
                {
                    return Target::Unknown;
                }
                (resolved.declaring, resolved.method.name.clone(), None)
            }
            "object_creation_expression" => {
                let outer = children(call).first().is_some_and(|first| first.kind() != "new");
                let body = children(call).iter().any(|part| part.kind() == "class_body");
                let Some(written) = call.child_by_field_name("type") else {
                    return Target::Unknown;
                };
                if outer || body {
                    return Target::Unknown;
                }
                let Some(Type::Class(class, arguments)) = self.printing.generic_type_node(written) else {
                    return Target::Unknown;
                };
                let diamond = written.kind() == "generic_type" && arguments.is_empty();
                if diamond {
                    return Target::Unknown;
                }
                (class, "<init>".to_string(), Some(arguments))
            }
            _ => return Target::Unknown,
        };
        super::unsafe_wildcard_params::parameter(self, &class, &name, arguments, position, call)
    }
}

/// The modifiers and the type of a declaration, where javac reads the annotations of its type.
pub fn heads<'t>(declaration: Node<'t>) -> Vec<Node<'t>> {
    children(declaration)
        .into_iter()
        .filter(|part| part.kind() == "modifiers" || declaration.child_by_field_name("type") == Some(*part))
        .collect()
}
