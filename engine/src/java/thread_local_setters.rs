//! Setters through which `ThreadLocalNeverRemoved` sees a field cleared (#4051): a setter of the field's own class
//! whose whole body passes its one parameter on to `set`, so a call with `null` (at a request reset hook, or in a
//! `finally` block) clears the field from any file of the run. A call with any other value clears nothing.
use super::helpers::has_modifier;
use super::thread_locals::TYPES;
use super::types::expr::unwrap;
use super::types::index::TypeIndex;
use super::types::project::JavaProject;
use super::types::scope::{FileScope, Resolver, enclosing_types};
use crate::engine::source::{SourceFile, parent};
use std::collections::HashSet;
use tree_sitter::Node;

/// A method: the class that declares it and its name.
pub(super) type MethodKey = (String, String);

/// The names of the source classes' fields of `TYPES`, and of the static or private one-parameter methods of the
/// classes that declare them (the only setters `passing_setter` accepts): a file that spells none of them is not read.
pub(super) struct Names {
    pub(super) fields: HashSet<String>,
    pub(super) setters: HashSet<String>,
}

pub(super) fn names_of(project: &JavaProject) -> Names {
    let classes = project.sources.keys().filter_map(|class| project.index.get(class));
    let holders: Vec<_> = classes
        .filter(|class| {
            class
                .fields
                .iter()
                .any(|field| TYPES.contains(&field.kind.name().as_str()))
        })
        .collect();
    let fields = holders
        .iter()
        .flat_map(|class| class.fields.iter())
        .filter(|field| TYPES.contains(&field.kind.name().as_str()));
    let methods = holders
        .iter()
        .flat_map(|class| class.methods.iter())
        .filter(|method| method.parameters.len() == 1 && (method.is_static || method.is_private));
    Names {
        fields: fields.map(|field| field.name.clone()).collect(),
        setters: methods.map(|method| method.name.clone()).collect(),
    }
}

/// The arguments of a call, comments left out.
pub(super) fn arguments_of(call: Node) -> Vec<Node> {
    let list = call.child_by_field_name("arguments");
    list.map(|list| {
        list.named_children(&mut list.walk())
            .filter(|part| !part.kind().ends_with("comment"))
            .collect()
    })
    .unwrap_or_default()
}

/// The method a call runs when its one argument is `null`, for the names of the setters' candidates only. A call in a lambda or an anonymous or local class is left out: it may run
/// later, on another thread, and clear nothing on the thread that set the value.
pub(super) fn reset_call(
    file: &SourceFile,
    resolver: &Resolver,
    setters: &HashSet<String>,
    call: Node,
) -> Option<MethodKey> {
    let name = file.text_of(call.child_by_field_name("name")?);
    let [argument] = arguments_of(call)[..] else {
        return None;
    };
    if !setters.contains(name) || !runs_in_place(call) || unwrap(argument).kind() != "null_literal" {
        return None;
    }
    let resolved = resolver.resolve_call(call)?;
    (resolved.method.parameters.len() == 1).then(|| (resolved.declaring, resolved.method.name.clone()))
}

/// The method around `field.set(value)` when it is a setter of the field's own class that does nothing else and
/// passes its one parameter on: `value` is the parameter, or `parameter != null ? ... : null`, so a `null` argument
/// clears the field. Only a `static` or `private` setter counts, since a subclass cannot override it and a call runs
/// this body. An overloaded name is left out, since a call cannot be told apart by name.
pub(super) fn passing_setter(
    file: &SourceFile,
    scope: &FileScope,
    index: &TypeIndex,
    call: Node,
    value: Node,
) -> Option<MethodKey> {
    let statement = parent(call).filter(|up| up.kind() == "expression_statement")?;
    let body = parent(statement).filter(|up| up.kind() == "block")?;
    let method = parent(body).filter(|up| up.kind() == "method_declaration")?;
    let lone = body
        .named_children(&mut body.walk())
        .filter(|part| !part.kind().ends_with("comment"))
        .count()
        == 1;
    let parameters = method.child_by_field_name("parameters")?;
    let formal: Vec<Node> = parameters
        .named_children(&mut parameters.walk())
        .filter(|part| !part.kind().ends_with("comment"))
        .collect();
    let [only] = formal[..] else { return None };
    let parameter = file.text_of(only.child_by_field_name("name")?);
    let fixed = has_modifier(method, "static") || has_modifier(method, "private");
    if !lone || !fixed || only.kind() != "formal_parameter" || !keeps_null(file, unwrap(value), parameter) {
        return None;
    }
    let class = enclosing_types(scope, method).into_iter().next()?;
    let name = file.text_of(method.child_by_field_name("name")?);
    let info = index.get(&class)?;
    let single = info
        .methods
        .iter()
        .filter(|candidate| candidate.name == name && candidate.parameters.len() == 1)
        .count()
        == 1;
    single.then(|| (class, name.to_string()))
}

/// `value` is `parameter`, or a conditional that gives `null` when `parameter` is `null`.
fn keeps_null(file: &SourceFile, value: Node, parameter: &str) -> bool {
    let is_parameter = |node: Node| node.kind() == "identifier" && file.text_of(node) == parameter;
    if is_parameter(value) {
        return true;
    }
    let side = |name: &str| value.child_by_field_name(name).map(unwrap);
    let Some(test) = side("condition").filter(|_| value.kind() == "ternary_expression") else {
        return false;
    };
    let operator = test
        .child_by_field_name("operator")
        .map(|op| file.text_of(op))
        .unwrap_or_default();
    let operands = [test.child_by_field_name("left"), test.child_by_field_name("right")];
    let null_check = operands.iter().flatten().any(|part| is_parameter(*part))
        && operands.iter().flatten().any(|part| part.kind() == "null_literal");
    let null_when = match operator {
        "!=" => side("alternative"),
        "==" => side("consequence"),
        _ => None,
    };
    null_check && null_when.is_some_and(|part| part.kind() == "null_literal")
}

/// No lambda, anonymous class or local class lies between the call and the method or initializer it is part of.
fn runs_in_place(call: Node) -> bool {
    let mut current = parent(call);
    while let Some(at) = current {
        let anonymous =
            at.kind() == "class_body" && parent(at).is_some_and(|up| up.kind() == "object_creation_expression");
        let local = at.kind() == "class_declaration" && parent(at).is_some_and(|up| up.kind() == "block");
        if at.kind() == "lambda_expression" || anonymous || local {
            return false;
        }
        current = parent(at);
    }
    true
}
