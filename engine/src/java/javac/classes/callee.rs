use crate::engine::source::{SourceFile, children, named_children, parent, walk};
use std::collections::BTreeSet;
use tree_sitter::Node;

const RETURN_TYPE_LAST: &[&str] = &["Function", "BiFunction", "IntFunction", "LongFunction", "DoubleFunction"];
const PARAMETER_TYPES_ONLY: &[&str] = &["Consumer", "Predicate", "Operator", "Comparator"];

type Variables = BTreeSet<String>;

#[derive(Default, PartialEq)]
struct Parameter {
    mentions: Variables,
    lambda_needs: Variables,
}

/// What the numbering of the classes in a call's arguments depends on. `infers` tells whether the compiler works out
/// type arguments of the called method itself: a class body on `<>` then waits for them, and so does a lambda without
/// parameter types whose parameters have one of those types. A method the file does not declare counts as inferring,
/// with no parameter known.
#[derive(PartialEq)]
pub(super) struct Callee {
    pub infers: bool,
    parameters: Vec<Parameter>,
}

impl Callee {
    pub fn of(file: &SourceFile, call: Node) -> Callee {
        let unknown = Callee { infers: true, parameters: Vec::new() };
        if !order_depends_on_callee(file, call) {
            return unknown;
        }
        let infers = match call.kind() {
            "object_creation_expression" => super::diamond(file, call),
            "enum_constant" | "explicit_constructor_invocation" => false,
            _ if call.child_by_field_name("type_arguments").is_some() => false,
            _ => return declared(file, call).unwrap_or(unknown),
        };
        Callee { infers, parameters: Vec::new() }
    }

    fn parameter(&self, position: usize) -> Option<&Parameter> {
        self.parameters.get(position).or(self.parameters.last())
    }

    /// The type variables that must be known before the compiler looks into the argument.
    pub fn awaited(&self, position: usize, argument: Node) -> Option<&Variables> {
        let needed = &self.parameter(position)?.lambda_needs;
        (!needed.is_empty() && has_untyped_lambda(argument)).then_some(needed)
    }

    pub fn shares(&self, position: usize, variables: &Variables) -> bool {
        self.parameter(position).is_some_and(|parameter| !parameter.mentions.is_disjoint(variables))
    }
}

/// Only two or more late arguments can swap places, and only around a class body on `<>` or a lambda without
/// parameter types. Every other call is left alone, so that a big class is not searched once per call.
fn order_depends_on_callee(file: &SourceFile, call: Node) -> bool {
    let list = call.child_by_field_name("arguments").or_else(|| children(call).into_iter().find(|part| part.kind() == "argument_list"));
    let late: Vec<Node> = list.map(super::arguments_of).unwrap_or_default().into_iter().filter(|argument| super::decided_late(file, *argument)).collect();
    late.len() > 1 && late.iter().any(|argument| super::inferred_class(file, super::unwrapped(*argument)) || has_untyped_lambda(*argument))
}

fn has_untyped_lambda(argument: Node) -> bool {
    match argument.kind() {
        "lambda_expression" => argument.child_by_field_name("parameters").is_some_and(|list| matches!(list.kind(), "identifier" | "inferred_parameters")),
        "parenthesized_expression" => named_children(argument).into_iter().any(has_untyped_lambda),
        "ternary_expression" => ["consequence", "alternative"].iter().filter_map(|field| argument.child_by_field_name(field)).any(has_untyped_lambda),
        _ => false,
    }
}

/// The method an unqualified call names, when the nearest class around the call that declares the name leaves no doubt
/// about what matters here.
fn declared(file: &SourceFile, call: Node) -> Option<Callee> {
    if call.child_by_field_name("object").is_some_and(|object| object.kind() != "this") {
        return None;
    }
    let name = file.text_of(call.child_by_field_name("name")?);
    let count = super::arguments_of(call.child_by_field_name("arguments")?).len();
    let mut around = parent(call);
    while let Some(holder) = around {
        let named: Vec<Node> = children(holder)
            .into_iter()
            .filter(|member| member.kind() == "method_declaration" && member.child_by_field_name("name").is_some_and(|own| file.text_of(own) == name))
            .collect();
        if !named.is_empty() {
            let mut fitting = named.into_iter().filter(|method| takes(*method, count)).map(|method| signature(file, method));
            let first = fitting.next()?;
            return fitting.all(|other| other == first).then_some(first);
        }
        around = parent(holder);
    }
    None
}

fn parameters_of(method: Node) -> Vec<Node> {
    let list = method.child_by_field_name("parameters").map(named_children).unwrap_or_default();
    list.into_iter().filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter")).collect()
}

fn takes(method: Node, count: usize) -> bool {
    let parameters = parameters_of(method);
    let spread = parameters.last().is_some_and(|last| last.kind() == "spread_parameter");
    parameters.len() == count || (spread && count + 1 >= parameters.len())
}

fn signature(file: &SourceFile, method: Node) -> Callee {
    let list = children(method).into_iter().find(|part| part.kind() == "type_parameters");
    let variables: Variables = list
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|variable| children(variable).into_iter().find(|part| matches!(part.kind(), "type_identifier" | "identifier")))
        .map(|variable| file.text_of(variable).to_string())
        .collect();
    let parameters = parameters_of(method).into_iter().map(|parameter| parameter_of(file, parameter, &variables)).collect();
    Callee { infers: !variables.is_empty(), parameters }
}

fn parameter_of(file: &SourceFile, parameter: Node, variables: &Variables) -> Parameter {
    let written = parameter.child_by_field_name("type").or_else(|| named_children(parameter).into_iter().find(|part| part.kind() == "generic_type"));
    Parameter {
        mentions: mentioned(file, parameter, variables),
        lambda_needs: written.map(|written| lambda_parameter_types(file, written)).unwrap_or_default().into_iter().flat_map(|part| mentioned(file, part, variables)).collect(),
    }
}

fn mentioned(file: &SourceFile, written: Node, variables: &Variables) -> Variables {
    let mut found = Variables::new();
    walk(written, |node| {
        if node.kind() == "type_identifier" && variables.contains(file.text_of(node)) {
            found.insert(file.text_of(node).to_string());
        }
    });
    found
}

/// The type arguments a functional interface of the JDK uses for the parameters of its method, not for its result.
fn lambda_parameter_types<'t>(file: &SourceFile, written: Node<'t>) -> Vec<Node<'t>> {
    let parts = children(written);
    let (Some(raw), Some(list)) = (parts.first(), parts.iter().find(|part| part.kind() == "type_arguments")) else { return Vec::new() };
    let name = file.text_of(*raw).rsplit('.').next().unwrap_or_default();
    let mut types = named_children(*list);
    if RETURN_TYPE_LAST.contains(&name) {
        types.pop();
        types
    } else if PARAMETER_TYPES_ONLY.iter().any(|suffix| name.ends_with(suffix)) || (name.starts_with("To") && name.ends_with("Function")) {
        types
    } else {
        Vec::new()
    }
}
