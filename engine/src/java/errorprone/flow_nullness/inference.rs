//! Error Prone's inference of a generic call's result (`NullnessQualifierInference`): whether its constraint graph
//! stays empty for a call, so the nullness assumed for the call's result stands.
use super::super::Context;
use super::calls::{declared, declared_names, from_names};
use crate::engine::source::{named_children, parent};
use crate::java::types::expr::{Binding, Call};
use crate::java::types::model::Type;
use std::sync::PoisonError;
use tree_sitter::Node;

/// Where a type variable's bound can carry an annotation the engine sees: the JDK has none, a source class shows them,
/// a class file lists its type annotations (whether javac reads them depends on the JDK: a marked one stays unknown).
/// `DefaultNotNull` on the class, a class around it or its package gives every bound a nullness.
fn bounds_known(context: &Context, class: &str) -> bool {
    let jdk = ["java.", "javax.", "jdk.", "sun."]
        .iter()
        .any(|prefix| class.starts_with(prefix));
    let index = context.resolver.index;
    let Some(info) = index.get(class) else { return jdk };
    if info.flags & crate::java::types::model::flag::SOURCE != 0 {
        return jdk || !annotated_bounds(context, class);
    }
    let defaulted = |name: &str| {
        index.get(name).is_some_and(|around| {
            around
                .class_annotations
                .iter()
                .any(|annotation| annotation.ends_with(".DefaultNotNull"))
        })
    };
    let mut around = class.to_string();
    while let Some(at) = around.rfind('.') {
        if defaulted(&around) {
            return false;
        }
        around.truncate(at);
    }
    jdk || !info.nullness_bounds && !defaulted(&format!("{}.package-info", info.package))
}

/// A source class whose file has a nullness annotation among its type parameters, or `DefaultNotNull` anywhere.
fn annotated_bounds(context: &Context, class: &str) -> bool {
    static SEEN: std::sync::Mutex<Option<std::collections::HashMap<String, bool>>> = std::sync::Mutex::new(None);
    let Some(path) = context.project.sources.get(class) else {
        return true;
    };
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    let known = seen.get_or_insert_with(Default::default);
    if let Some(found) = known.get(path) {
        return *found;
    }
    let text = if *path == context.file.path {
        Some(context.file.text.clone())
    } else {
        std::fs::read_to_string(path).ok()
    };
    let found = text.is_none_or(|text| annotated_parameters(&text));
    known.insert(path.clone(), found);
    found
}

/// Whether a type variable's declaration in the file may give its bound a nullness, or a supertype clause may give a
/// type argument one.
fn annotated_parameters(text: &str) -> bool {
    annotated_text(text)
        && crate::engine::runner::parse_text(text, &crate::java::Java)
            .is_none_or(|tree| annotated_in(tree.root_node(), text))
}

fn annotated_in(root: Node, text: &str) -> bool {
    let mut found = root.has_error() || text.contains("DefaultNotNull");
    crate::engine::source::walk(root, |node| {
        found |= matches!(
            node.kind(),
            "type_parameters" | "superclass" | "super_interfaces" | "extends_interfaces"
        ) && annotated_text(&text[node.byte_range()]);
    });
    found
}

/// `annotated_parameters` of the file being checked, asked of its tree once.
fn own_parameters(context: &Context) -> bool {
    let text = &context.file.text;
    *context
        .nullness
        .annotated_bounds
        .get_or_init(|| annotated_text(text) && annotated_in(context.file.tree.root_node(), text))
}

fn callee_quiet(context: &Context, call: &Call) -> bool {
    let detail = &call.method.detail;
    declared(call).is_none()
        && detail.nullable_types.is_empty()
        && !detail.nullness_marks
        && parameters_quiet(context, call)
}

fn parameters_quiet(context: &Context, call: &Call) -> bool {
    let detail = &call.method.detail;
    detail
        .parameter_annotations
        .iter()
        .all(|names| from_names(names.iter().map(String::as_str)).is_none())
        && bounds_known(context, &call.declaring)
}

/// Whether an expression brings no fact into the graph where a call's argument or receiver takes part. A write only
/// adds a fact for `null`, a literal, `new` or `this` itself (on the expression's own type, so `nested` places, inside
/// type arguments, take none from them); a name adds its declared annotations, a call its own constraints. javac reads
/// a minus sign before a number as part of the literal. Anything else, a parenthesized expression too, is a tree the
/// inference never looks at.
fn quiet(context: &Context, expression: Node, depth: usize, nested: bool) -> bool {
    match expression.kind() {
        "null_literal" | "this" | "true" | "false" | "string_literal" | "text_block" | "character_literal" => nested,
        kind if kind.ends_with("_literal") && kind != "class_literal" => nested,
        "object_creation_expression" | "array_creation_expression" => nested && !created_marked(context, expression),
        "method_invocation" => depth < 8 && call_quiet(context, expression, depth + 1, None),
        "unary_expression"
            if !nested
                && named_children(expression)
                    .iter()
                    .any(|operand| operand.kind().ends_with("_literal")) =>
        {
            false
        }
        "assignment_expression" | "explicit_constructor_invocation" => false,
        _ => unmarked(context, expression, depth, nested),
    }
}

/// Whether the expression's type carries no nullness type annotation where it reaches the call's inferred types:
/// javac keeps type annotations on the types it infers (an element of `@Nullable T[]`, a type argument), and Error
/// Prone reads them on the call's own type.
fn unmarked(context: &Context, expression: Node, depth: usize, nested: bool) -> bool {
    let field_unmarked = |class: &crate::java::types::model::ClassInfo, field: &crate::java::types::model::Field| {
        let marked = field
            .annotations
            .iter()
            .chain(&field.type_marks)
            .any(|name| crate::java::types::typemarks::nullness_relevant(name));
        let binary_arguments = class.flags & crate::java::types::model::flag::SOURCE == 0
            && matches!(&field.generic, Type::Class(_, arguments) if !arguments.is_empty());
        !marked
            && !matches!(field.generic, Type::Variable(_))
            && bounds_known(context, &class.name)
            && !(nested && binary_arguments)
    };
    match expression.kind() {
        "identifier" => match context.resolver.binding(expression, context.text(expression)) {
            Some(Binding::Field(_, class, field)) => field_unmarked(class, field),
            Some(Binding::Local(kind)) => {
                let plain = matches!(kind, Some(Type::Class(..) | Type::Array(_) | Type::Primitive(_)));
                plain
                    && local_unannotated(context, expression)
                    && !(local_generic(context, expression) && own_parameters(context))
            }
            None => false,
        },
        "field_access" => {
            let object = expression.child_by_field_name("object");
            let through = object.is_none_or(|object| {
                matches!(object.kind(), "this" | "super") && !annotated_text(&context.file.text)
                    || super::places::type_name(context, object)
                    || depth < 8 && unmarked(context, object, depth + 1, true)
            });
            through
                && super::places::field_of(context, expression)
                    .is_some_and(|(class, field, _)| field_unmarked(class, field))
        }
        "array_access" => expression
            .child_by_field_name("array")
            .is_some_and(|array| depth < 8 && unmarked(context, array, depth + 1, true)),
        "parenthesized_expression" => named_children(expression)
            .into_iter()
            .find(|inner| !inner.kind().ends_with("comment"))
            .is_some_and(|inner| depth < 8 && unmarked(context, inner, depth + 1, nested)),
        "method_invocation" => depth < 8 && call_quiet(context, expression, depth + 1, None),
        "ternary_expression" => ["consequence", "alternative"].iter().all(|arm| {
            expression
                .child_by_field_name(arm)
                .is_some_and(|arm| depth < 8 && unmarked_or_fact(context, arm, depth + 1))
        }),
        "object_creation_expression" | "array_creation_expression" => !created_marked(context, expression),
        "cast_expression" => !expression
            .child_by_field_name("type")
            .is_some_and(|kind| context.text(kind).contains('@')),
        "lambda_expression"
        | "method_reference"
        | "binary_expression"
        | "unary_expression"
        | "instanceof_expression"
        | "update_expression"
        | "class_literal"
        | "this" => true,
        kind if kind.ends_with("_literal") => true,
        _ => !annotated_text(&context.file.text),
    }
}

/// The written type of a `new` expression, without the body of an anonymous class.
fn created_marked(context: &Context, creation: Node) -> bool {
    let written = |field: &str| {
        creation
            .child_by_field_name(field)
            .is_some_and(|part| context.text(part).contains('@'))
    };
    written("type")
        || written("type_arguments")
        || written("dimensions")
        || creation.kind() == "array_creation_expression" && context.text(creation).contains('@')
}

fn unmarked_or_fact(context: &Context, arm: Node, depth: usize) -> bool {
    arm.kind().ends_with("_literal") || matches!(arm.kind(), "this") || unmarked(context, arm, depth, true)
}

/// Whether a local's declared type holds a type variable, whose bound may carry an annotation.
fn local_generic(context: &Context, identifier: Node) -> bool {
    let Some(found) = super::super::vars::named(context, identifier) else {
        return true;
    };
    let (holder, declarator) = match found {
        super::super::vars::Named::Variable(at) if at.kind() == "variable_declarator" => {
            (parent(at).unwrap_or(at), Some(at))
        }
        super::super::vars::Named::Variable(at) | super::super::vars::Named::Other(at) => (at, None),
    };
    let mut named = Vec::new();
    match context.resolver.generic_declared_type(holder, declarator) {
        Some(kind) => variables(&kind, &mut named),
        None => return true,
    }
    !named.is_empty()
}

fn local_unannotated(context: &Context, identifier: Node) -> bool {
    let Some(found) = super::super::vars::named(context, identifier) else {
        return false;
    };
    let (super::super::vars::Named::Variable(at) | super::super::vars::Named::Other(at)) = found;
    let declaration = if at.kind() == "variable_declarator" {
        parent(at).unwrap_or(at)
    } else {
        at
    };
    let text = context.text(declaration.child_by_field_name("type").unwrap_or(declaration));
    from_names(declared_names(context.file, declaration)).is_none() && !text.contains('@')
}

/// A call whose own constraints stay empty: an unannotated callee, and quiet arguments and receiver. Error Prone asks
/// `NullnessQualifierInference` for the result of a call whose declared result is a type variable; its constraint graph
/// only holds a fact where a literal, `new`, `this` or `null` is passed or written, or where a nullness annotation is in
/// reach. Otherwise the answer is empty and the assumed nullness stands, and only then does the engine answer.
fn call_quiet(context: &Context, call: Node, depth: usize, wanted: Option<&[String]>) -> bool {
    context
        .resolver
        .resolve_call(call)
        .is_some_and(|resolved| callee_quiet(context, &resolved) && operands_quiet(context, call, depth, wanted))
}

/// Whether a call's arguments and receiver bring no fact into the graph.
fn operands_quiet(context: &Context, call: Node, depth: usize, wanted: Option<&[String]>) -> bool {
    let Some(resolved) = context.resolver.resolve_call(call) else {
        return false;
    };
    let mut named = Vec::new();
    variables(&resolved.method.generic_returns, &mut named);
    let wanted = wanted.unwrap_or(&named);
    super::places::arguments(call)
        .into_iter()
        .enumerate()
        .all(
            |(at, argument)| match formal(&resolved, at).map(|kind| tie(kind, wanted)) {
                Some(Tie::None) => true,
                Some(Tie::Nested) => quiet(context, argument, depth, true),
                _ => quiet(context, argument, depth, false),
            },
        )
        && match call.child_by_field_name("object") {
            Some(object) => receiver_quiet(context, object, depth),
            None => !own_parameters(context),
        }
}

/// The declared type of a call's parameter at a position, as Error Prone lines arguments up (`expandVarargsToArity`):
/// every argument from the last parameter of a variable arity method on takes its element type.
fn formal(call: &Call, at: usize) -> Option<&Type> {
    let formals = &call.method.generic_parameters;
    let last = formals.len().checked_sub(1)?;
    match formals.get(at.min(last))? {
        Type::Array(element) if call.method.varargs && at >= last => Some(element),
        kind => Some(kind),
    }
}

enum Tie {
    None,
    Top,
    Nested,
}

/// How a parameter type mentions the type variables the result hangs on: as itself, inside type arguments, or not.
fn tie(kind: &Type, wanted: &[String]) -> Tie {
    match kind {
        Type::Variable(name) if wanted.contains(name) => Tie::Top,
        _ if mentions_any(kind, wanted) => Tie::Nested,
        _ => Tie::None,
    }
}

fn mentions_any(kind: &Type, wanted: &[String]) -> bool {
    match kind {
        Type::Variable(name) => wanted.contains(name),
        Type::Class(_, arguments) => arguments.iter().any(|argument| mentions_any(argument, wanted)),
        Type::Array(element) | Type::Bounded(_, element) => mentions_any(element, wanted),
        Type::Primitive(_) | Type::Wildcard | Type::Null => false,
    }
}

fn variables(kind: &Type, into: &mut Vec<String>) {
    match kind {
        Type::Variable(name) => into.push(name.clone()),
        Type::Class(_, arguments) => arguments.iter().for_each(|argument| variables(argument, into)),
        Type::Array(element) | Type::Bounded(_, element) => variables(element, into),
        Type::Primitive(_) | Type::Wildcard | Type::Null => {}
    }
}

/// A receiver ties the call to the type arguments of its own type, which also make up the call's inferred type: `this`
/// and `super` (or no receiver) carry those of the class's declaration, a `new` expression those it writes. A class
/// name carries none.
fn receiver_quiet(context: &Context, receiver: Node, depth: usize) -> bool {
    if super::places::type_name(context, receiver) {
        return true;
    }
    match receiver.kind() {
        "this" | "super" => !own_parameters(context),
        "object_creation_expression" => !created_marked(context, receiver),
        _ => quiet(context, receiver, depth, true),
    }
}

/// Whether the place the call's result goes to adds nothing: a write to an unannotated target that is not a type
/// variable, or an argument of a quiet call.
fn context_quiet(context: &Context, call: Node, depth: usize) -> bool {
    let mut at = call;
    while let Some(above) = parent(at).filter(|above| above.kind() == "parenthesized_expression") {
        at = above;
    }
    let Some(above) = parent(at) else { return true };
    match above.kind() {
        "argument_list" => match parent(above).map(|outer| (outer.kind(), outer)) {
            Some(("method_invocation", outer)) => {
                let Some(resolved) = context.resolver.resolve_call(outer) else {
                    return false;
                };
                let at = super::places::arguments(outer)
                    .iter()
                    .position(|argument| *argument == at);
                let mut wanted = Vec::new();
                if let Some(kind) = at.and_then(|at| formal(&resolved, at)) {
                    variables(kind, &mut wanted);
                }
                depth < 8
                    && call_quiet(context, outer, depth + 1, Some(&wanted))
                    && context_quiet(context, outer, depth + 1)
            }
            Some(("object_creation_expression", _)) => true,
            _ => false,
        },
        "method_invocation" if above.child_by_field_name("object") == Some(at) => {
            let Some(resolved) = context.resolver.resolve_call(above) else {
                return false;
            };
            let mut wanted = Vec::new();
            resolved
                .method
                .generic_parameters
                .iter()
                .chain([&resolved.method.generic_returns])
                .for_each(|kind| variables(kind, &mut wanted));
            depth < 8
                && call_quiet(context, above, depth + 1, Some(&wanted))
                && context_quiet(context, above, depth + 1)
        }
        "variable_declarator" => {
            let Some(declaration) = parent(above) else { return false };
            let written = declaration
                .child_by_field_name("type")
                .map_or_default(|kind| context.text(kind));
            !written.contains('@')
                && from_names(declared_names(context.file, declaration)).is_none()
                && !type_variable(context, declaration, above)
        }
        "assignment_expression" if above.child_by_field_name("right") == Some(at) => {
            let plain = above
                .child_by_field_name("operator")
                .is_none_or(|operator| operator.kind() == "=");
            !plain || depth < 8 && target_quiet(context, above) && context_quiet(context, above, depth + 1)
        }
        "return_statement" => returned_quiet(context, above),
        "lambda_expression" => true,
        "assignment_expression" => false,
        _ => true,
    }
}

/// A plain write whose target type adds nothing (`visitAssignment` passes no symbol, so only type annotations count):
/// a local or a field, unannotated, and not of a type variable.
fn target_quiet(context: &Context, assignment: Node) -> bool {
    let Some(target) = assignment
        .child_by_field_name("left")
        .map(crate::java::flow::cfg::unwrap)
    else {
        return false;
    };
    let field_quiet = |class: &crate::java::types::model::ClassInfo, field: &crate::java::types::model::Field| {
        let marked = field
            .annotations
            .iter()
            .chain(&field.type_marks)
            .any(|name| crate::java::types::typemarks::nullness_relevant(name));
        !marked && !matches!(field.generic, Type::Variable(_)) && bounds_known(context, &class.name)
    };
    match target.kind() {
        "identifier" => match context.resolver.binding(target, context.text(target)) {
            Some(Binding::Field(_, class, field)) => field_quiet(class, field),
            Some(Binding::Local(Some(Type::Class(..) | Type::Array(_)))) => local_unannotated(context, target),
            _ => false,
        },
        "field_access" => {
            super::places::field_of(context, target).is_some_and(|(class, field, _)| field_quiet(class, field))
        }
        _ => false,
    }
}

/// A `return` in a method whose result type adds nothing: no nullness annotation on the method or its result type,
/// not a type variable, and no `DefaultNotNull` in reach. Inside a lambda Error Prone adds no constraint.
fn returned_quiet(context: &Context, statement: Node) -> bool {
    let Some(owner) =
        crate::engine::source::ancestor(statement, &["lambda_expression", "method_declaration", "class_body"])
    else {
        return false;
    };
    match owner.kind() {
        "lambda_expression" => true,
        "method_declaration" => {
            let written = owner
                .child_by_field_name("type")
                .map_or_default(|kind| context.text(kind));
            let variable = owner
                .child_by_field_name("type")
                .and_then(|kind| context.resolver.generic_type_node(kind))
                .is_none_or(|kind| matches!(kind, Type::Variable(_)));
            !written.contains('@')
                && !(variable && annotated_text(&context.file.text))
                && from_names(declared_names(context.file, owner)).is_none()
                && !context.file.text.contains("DefaultNotNull")
        }
        _ => false,
    }
}

/// Whether a declared variable's type may be a type variable, or is `var` of a type the engine cannot vouch for.
fn type_variable(context: &Context, declaration: Node, declarator: Node) -> bool {
    let written = declaration.child_by_field_name("type");
    if written.is_some_and(|kind| context.text(kind) == "var") {
        let value = declarator.child_by_field_name("value");
        let inferred = value.and_then(|value| context.resolver.wildcards().type_of(value));
        return !matches!(inferred, Some(Type::Class(..) | Type::Array(_))) || annotated_text(&context.file.text);
    }
    match context.resolver.generic_declared_type(declaration, Some(declarator)) {
        Some(Type::Class(..) | Type::Array(_) | Type::Primitive(_)) => false,
        Some(Type::Variable(_)) => own_parameters(context),
        _ => true,
    }
}

/// Whether the text writes an annotation Error Prone counts for nullness, by its simple name, or `DefaultNotNull`.
fn annotated_text(text: &str) -> bool {
    text.split('@').skip(1).any(|after| {
        let name: String = after
            .trim_start()
            .chars()
            .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '$' | '.'))
            .collect();
        let simple = name.rsplit('.').next().unwrap_or_default();
        crate::java::types::typemarks::nullness_relevant(simple)
            || simple == "DefaultNotNull"
            || simple.contains("Nullness")
            || simple.starts_with("Proto")
    })
}

/// `empty` as a javac that reads no type annotation from the callee's class file sees it: without what the file says
/// about the result.
pub fn empty_without_result_marks(context: &Context, call: Node) -> bool {
    context
        .resolver
        .resolve_call(call)
        .is_some_and(|resolved| parameters_quiet(context, &resolved))
        && operands_quiet(context, call, 0, None)
        && context_quiet(context, call, 0)
}

/// Whether Error Prone's inference has nothing to say about this call's result, so the assumed nullness stands.
pub fn empty(context: &Context, call: Node) -> bool {
    call_quiet(context, call, 0, None) && context_quiet(context, call, 0)
}
