use crate::engine::nodes::sitter::code_children;
use crate::engine::source::{SourceFile, children, named_children, parent, walk};
use std::collections::BTreeSet;
use tree_sitter::Node;

const RETURN_TYPE_LAST: &[&str] = &[
    "Function",
    "BiFunction",
    "IntFunction",
    "LongFunction",
    "DoubleFunction",
];
const PARAMETER_TYPES_ONLY: &[&str] = &[
    "BiConsumer",
    "BiPredicate",
    "BinaryOperator",
    "Comparator",
    "Consumer",
    "ObjDoubleConsumer",
    "ObjIntConsumer",
    "ObjLongConsumer",
    "Predicate",
    "ToDoubleBiFunction",
    "ToDoubleFunction",
    "ToIntBiFunction",
    "ToIntFunction",
    "ToLongBiFunction",
    "ToLongFunction",
    "UnaryOperator",
];
const INHERITANCE: &[&str] = &["superclass", "super_interfaces", "extends_interfaces"];

type Variables = BTreeSet<String>;

#[derive(Default, PartialEq)]
struct Parameter {
    mentions: Variables,
    lambda_needs: Variables,
}

/// What the numbering of the classes in a call's arguments depends on. `infers` tells whether the compiler works out
/// type arguments of the called method itself: a class body on `<>` then waits for them, and so does a lambda without
/// parameter types whose parameters have one of those types. A method the file does not declare, or leaves in doubt,
/// counts as inferring, with no parameter known.
#[derive(PartialEq)]
pub(super) struct Callee {
    pub infers: bool,
    parameters: Vec<Parameter>,
}

impl Callee {
    pub fn of(file: &SourceFile, call: Node) -> Callee {
        let unknown = Callee {
            infers: true,
            parameters: Vec::new(),
        };
        let late = late_arguments(file, call);
        if !order_depends_on_callee(file, &late) {
            return unknown;
        }
        if call.kind() == "method_invocation" {
            if call.child_by_field_name("type_arguments").is_some() {
                return Callee {
                    infers: false,
                    parameters: Vec::new(),
                };
            }
            let Some(mut callee) = declared(file, call) else {
                return unknown;
            };
            if late.iter().any(|argument| passes_untyped_lambda(*argument)) {
                callee.parameters.clear();
            }
            return callee;
        }
        let infers = super::diamond(file, call) || names_generic_constructor(file, call);
        Callee {
            infers,
            parameters: Vec::new(),
        }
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
        self.parameter(position)
            .is_some_and(|parameter| !parameter.mentions.is_disjoint(variables))
    }
}

fn late_arguments<'t>(file: &SourceFile, call: Node<'t>) -> Vec<Node<'t>> {
    let list = call
        .child_by_field_name("arguments")
        .or_else(|| children(call).into_iter().find(|part| part.kind() == "argument_list"));
    list.map(code_children)
        .unwrap_or_default()
        .into_iter()
        .filter(|argument| super::decided_late(file, *argument))
        .collect()
}

/// Only two or more late arguments can swap places, and only around a class body on `<>` or a lambda without
/// parameter types. Every other call is left alone, so that a big class is not searched once per call.
fn order_depends_on_callee(file: &SourceFile, late: &[Node]) -> bool {
    late.len() > 1
        && late
            .iter()
            .any(|argument| super::inferred_class(file, super::unwrapped(*argument)) || has_untyped_lambda(*argument))
}

fn has_untyped_lambda(argument: Node) -> bool {
    match argument.kind() {
        "lambda_expression" => argument
            .child_by_field_name("parameters")
            .is_some_and(|list| matches!(list.kind(), "identifier" | "inferred_parameters")),
        "parenthesized_expression" => named_children(argument).into_iter().any(has_untyped_lambda),
        "ternary_expression" => ["consequence", "alternative"]
            .iter()
            .filter_map(|field| argument.child_by_field_name(field))
            .any(has_untyped_lambda),
        _ => false,
    }
}

/// A call that is handed a lambda without parameter types waits like the lambda does, so the two keep their order.
fn passes_untyped_lambda(argument: Node) -> bool {
    let call = super::unwrapped(argument);
    let list = children(call).into_iter().find(|part| part.kind() == "argument_list");
    matches!(call.kind(), "method_invocation" | "object_creation_expression")
        && list
            .map(code_children)
            .unwrap_or_default()
            .into_iter()
            .any(|inner| has_untyped_lambda(inner) || passes_untyped_lambda(inner))
}

fn any_node(file: &SourceFile, holds: impl Fn(Node) -> bool) -> bool {
    let mut found = false;
    walk(file.tree.root_node(), |node| found = found || holds(node));
    found
}

/// Whether the call may run a constructor of the file that has type parameters of its own. `this(...)`, `super(...)`
/// and enum constants name no class, so any such constructor counts.
fn names_generic_constructor(file: &SourceFile, call: Node) -> bool {
    let created = call.child_by_field_name("type").map(|written| {
        let raw = children(written)
            .into_iter()
            .next()
            .filter(|_| written.kind() == "generic_type")
            .unwrap_or(written);
        file.text_of(raw).rsplit('.').next().unwrap_or_default()
    });
    any_node(file, |node| {
        node.kind() == "constructor_declaration"
            && children(node).iter().any(|part| part.kind() == "type_parameters")
            && created.is_none_or(|created| {
                node.child_by_field_name("name")
                    .is_some_and(|own| file.text_of(own) == created)
            })
    })
}

fn inherits(body: Node) -> bool {
    parent(body).is_some_and(|owner| {
        matches!(owner.kind(), "object_creation_expression" | "enum_constant")
            || children(owner).iter().any(|part| INHERITANCE.contains(&part.kind()))
    })
}

/// The method an unqualified call names, when the nearest class around the call that declares the name leaves no doubt
/// about what matters here. A class on the way that inherits may take the method from another class of the file.
fn declared(file: &SourceFile, call: Node) -> Option<Callee> {
    if call
        .child_by_field_name("object")
        .is_some_and(|object| object.kind() != "this")
    {
        return None;
    }
    let name = file.text_of(call.child_by_field_name("name")?);
    let count = code_children(call.child_by_field_name("arguments")?).len();
    let is_named = |member: Node| {
        member.kind() == "method_declaration"
            && member
                .child_by_field_name("name")
                .is_some_and(|own| file.text_of(own) == name)
    };
    let mut around = parent(call);
    let mut inherited = false;
    while let Some(holder) = around {
        inherited = inherited || (holder.kind().ends_with("_body") && inherits(holder));
        let named: Vec<Node> = children(holder)
            .into_iter()
            .filter(|member| is_named(*member))
            .collect();
        if !named.is_empty() {
            if inherited
                && any_node(file, |node| {
                    is_named(node) && parent(node).is_none_or(|body| body.id() != holder.id())
                })
            {
                return None;
            }
            let mut fitting = named
                .into_iter()
                .filter(|method| takes(*method, count))
                .map(|method| signature(file, method));
            let first = fitting.next()?;
            return fitting.all(|other| other == first).then_some(first);
        }
        around = parent(holder);
    }
    None
}

fn parameters_of(method: Node) -> Vec<Node> {
    let list = method
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    list.into_iter()
        .filter(|part| matches!(part.kind(), "formal_parameter" | "spread_parameter"))
        .collect()
}

fn takes(method: Node, count: usize) -> bool {
    let parameters = parameters_of(method);
    let spread = parameters.last().is_some_and(|last| last.kind() == "spread_parameter");
    parameters.len() == count || (spread && count + 1 >= parameters.len())
}

fn signature(file: &SourceFile, method: Node) -> Callee {
    let list = children(method)
        .into_iter()
        .find(|part| part.kind() == "type_parameters");
    let variables: Variables = list
        .map(named_children)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|variable| {
            children(variable)
                .into_iter()
                .find(|part| matches!(part.kind(), "type_identifier" | "identifier"))
        })
        .map(|variable| file.text_of(variable).to_string())
        .collect();
    let parameters = parameters_of(method)
        .into_iter()
        .map(|parameter| parameter_of(file, parameter, &variables))
        .collect();
    Callee {
        infers: !variables.is_empty(),
        parameters,
    }
}

fn parameter_of(file: &SourceFile, parameter: Node, variables: &Variables) -> Parameter {
    let written = parameter.child_by_field_name("type").or_else(|| {
        named_children(parameter)
            .into_iter()
            .find(|part| part.kind() == "generic_type")
    });
    Parameter {
        mentions: mentioned(file, parameter, variables),
        lambda_needs: written
            .map(|written| lambda_parameter_types(file, written))
            .unwrap_or_default()
            .into_iter()
            .flat_map(|part| mentioned(file, part, variables))
            .collect(),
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
    let (Some(raw), Some(list)) = (parts.first(), parts.iter().find(|part| part.kind() == "type_arguments")) else {
        return Vec::new();
    };
    let name = file.text_of(*raw).rsplit('.').next().unwrap_or_default();
    let mut types = named_children(*list);
    if RETURN_TYPE_LAST.contains(&name) {
        types.pop();
        types
    } else if PARAMETER_TYPES_ONLY.contains(&name) {
        types
    } else {
        Vec::new()
    }
}
