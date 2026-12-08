//! What Error Prone's nullness propagation knows about calls (`NullnessPropagationTransfer`, `NullnessAnnotations`): the
//! nullness a result is declared or assumed to have, and the arguments a call proves non-null or null.
use super::super::Context;
use super::Nullness;
use crate::engine::source::{children, named_children, parent};
use crate::java::types::expr::{Binding, Call};
use crate::java::types::model::Type;
use tree_sitter::Node;

/// `NullnessAnnotations.fromAnnotationSimpleNames`: the annotations named like a nullness annotation, met by their
/// greatest lower bound.
pub fn from_names<'n>(names: impl IntoIterator<Item = &'n str>) -> Option<Nullness> {
    names
        .into_iter()
        .map(|name| name.split('#').next().unwrap_or(name))
        .map(|name| name.rsplit(['.', '$']).next().unwrap_or(name))
        .filter_map(|name| {
            let bare = name.strip_prefix("Recently").unwrap_or(name);
            let nullable = matches!(bare, "Nullable" | "NullableDecl" | "NullableType")
                || matches!(name, "CheckForNull" | "PolyNull" | "MonotonicNonNull" | "MonotonicNonNullDecl")
                || matches!(name, "ProtoMethodMayReturnNull" | "ProtoMethodAcceptsNullParameter" | "ProtoPassThroughNullness");
            let non_null = matches!(bare, "NonNull" | "NonNullDecl" | "NonNullType") || matches!(name, "NotNull" | "Nonnull");
            if nullable {
                Some(Nullness::Nullable)
            } else if non_null {
                Some(Nullness::NonNull)
            } else {
                None
            }
        })
        .reduce(Nullness::glb)
}

/// The annotations a declaration carries on its modifiers and on its declared type itself (not on type arguments).
pub fn declared_names<'f>(file: &'f crate::engine::source::SourceFile, declaration: Node) -> Vec<&'f str> {
    let mut names = crate::java::helpers::annotation_names(file, declaration);
    let annotation = |part: Node| matches!(part.kind(), "marker_annotation" | "annotation");
    let mut kind = declaration.child_by_field_name("type");
    while let Some(written) = kind {
        for part in children(written).into_iter().filter(|part| annotation(*part) || part.kind() == "dimensions") {
            let found = if part.kind() == "dimensions" { children(part).into_iter().filter(|inner| annotation(*inner)).collect() } else { vec![part] };
            names.extend(found.into_iter().filter_map(|found| found.child_by_field_name("name")).map(|name| file.text_of(name)));
        }
        kind = (written.kind() == "annotated_type").then(|| named_children(written).into_iter().find(|part| !annotation(*part))).flatten();
    }
    names
}

/// `fromAnnotationsOn(methodSymbol)`: what the method's result type and then the method itself are annotated with.
pub fn declared(call: &Call) -> Option<Nullness> {
    let detail = &call.method.detail;
    from_names(detail.result_marks.iter().map(String::as_str)).or_else(|| from_names(detail.annotations.iter().map(String::as_str)))
}

const NON_NULL_CLASSES: [&str; 9] = [
    "com.google.common.base.Optional", "com.google.common.base.Preconditions", "com.google.common.base.Verify", "java.lang.String",
    "java.math.BigInteger", "java.math.BigDecimal", "com.google.common.primitives.UnsignedInteger", "com.google.common.primitives.UnsignedLong",
    "java.util.Objects",
];
const VALUE_OF: [&str; 10] = [
    "java.lang.Boolean", "java.lang.Byte", "java.lang.Character", "java.lang.Double", "java.lang.Float", "java.lang.Integer", "java.lang.Long",
    "java.lang.Short", "java.lang.Enum", "java.lang.String",
];
const NON_NULL_METHODS: [(&str, &str); 5] = [
    ("com.google.common.io.Files", "toString"), ("java.lang.Class", "getName"), ("java.lang.Class", "getSimpleName"), ("java.lang.Class", "forName"),
    ("java.nio.charset.Charset", "forName"),
];

/// `ReturnValueIsNonNull`: the methods whose result Error Prone assumes is never null.
pub fn assumed_non_null(index: &crate::java::types::index::TypeIndex, call: &Call) -> bool {
    let (class, method) = (call.declaring.as_str(), call.method.name.as_str());
    (method == "valueOf" && VALUE_OF.contains(&class))
        || matches!(call.method.returns, Type::Primitive(_))
        || (method.starts_with("get") && call.method.parameters.is_empty() && !call.method.is_static && index.is_subtype(class, "com.google.protobuf.AbstractMessageLite"))
        || NON_NULL_CLASSES.contains(&class)
        || NON_NULL_METHODS.contains(&(class, method))
}

/// Whether the declared result type is a type variable of the method or its class (`hasGenericResult`).
pub fn generic_result(call: &Call) -> bool {
    matches!(call.method.generic_returns, Type::Variable(_))
}

/// `AccessPath.isAutoValueAccessor`: an abstract method without arguments, called on a class (by its static type, or
/// the method's own class without a receiver) annotated `@AutoValue`.
pub fn auto_value_accessor(context: &Context, node: Node, call: &Call, arguments: usize) -> bool {
    let receiver = match node.child_by_field_name("object") {
        Some(object) => match context.resolver.type_of(object) {
            Some(Type::Class(name, _)) => name,
            _ => return false,
        },
        None => call.declaring.clone(),
    };
    let class = context.resolver.index.get(&receiver);
    arguments == 0 && call.method.is_abstract && class.is_some_and(|class| !class.is_interface && class.class_annotations.iter().any(|name| name == "com.google.auto.value.AutoValue"))
}

/// The argument positions a call proves non-null once it returns (`REQUIRED_NON_NULL_PARAMETERS`); a negative position
/// counts from the end.
pub fn required(call: &Call) -> Option<i64> {
    match (call.declaring.as_str(), call.method.name.as_str()) {
        ("java.util.Objects", "requireNonNull") | ("com.google.common.base.Preconditions", "checkNotNull") | ("com.google.common.base.Verify", "verifyNotNull") => Some(0),
        ("junit.framework.Assert" | "org.junit.Assert", "assertNotNull") => Some(-1),
        _ => None,
    }
}

/// What a boolean call proves about its first argument when it returns true and when it returns false
/// (`NULL_IMPLIES_TRUE_PARAMETERS`, `NONNULL_IFF_TRUE_PARAMETERS`, `NULL_IFF_TRUE_PARAMETERS`).
pub fn conditional(call: &Call) -> (Option<Nullness>, Option<Nullness>) {
    match (call.declaring.as_str(), call.method.name.as_str()) {
        ("com.google.common.base.Strings", "isNullOrEmpty") | ("android.text.TextUtils", "isEmpty") => (None, Some(Nullness::NonNull)),
        ("java.util.Objects", "nonNull") => (Some(Nullness::NonNull), Some(Nullness::Null)),
        ("java.util.Objects", "isNull") => (Some(Nullness::Null), Some(Nullness::NonNull)),
        _ => (None, None),
    }
}

/// Whether a resolved call's name is one the tables above know, so an unresolved call by that name leaves them unsure.
pub fn tabled_name(name: &str) -> bool {
    matches!(name, "requireNonNull" | "checkNotNull" | "verifyNotNull" | "assertNotNull" | "isNullOrEmpty" | "isEmpty" | "nonNull" | "isNull" | "equals")
}

// Error Prone asks `NullnessQualifierInference` for the result of a call whose declared result is a type variable. Its
// constraint graph only holds a fact where a literal, `new`, `this` or `null` is passed or written, or where a
// nullness annotation (on a declaration, a type argument or a type variable's bound) is in reach; otherwise the answer
// is empty and the assumed nullness stands. The engine answers only in that quiet case.

/// Where a type variable's bound can carry an annotation the engine sees: the JDK has none, a source class shows them.
fn bounds_known(context: &Context, class: &str) -> bool {
    let jdk = ["java.", "javax.", "jdk.", "sun."].iter().any(|prefix| class.starts_with(prefix));
    jdk || context.resolver.index.get(class).is_some_and(|info| info.flags & crate::java::types::model::flag::SOURCE != 0 && !annotated_bounds(context, class))
}

/// A source class whose file names a nullness annotation anywhere: its type parameters may carry one.
fn annotated_bounds(context: &Context, class: &str) -> bool {
    static SEEN: std::sync::Mutex<Option<std::collections::HashMap<String, bool>>> = std::sync::Mutex::new(None);
    let Some(path) = context.project.sources.get(class) else { return true };
    let mut seen = SEEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let known = seen.get_or_insert_with(Default::default);
    if let Some(found) = known.get(path) {
        return *found;
    }
    let text = if *path == context.file.path { Some(context.file.text.clone()) } else { std::fs::read_to_string(path).ok() };
    let names = ["Nullable", "NonNull", "NotNull", "Nonnull", "CheckForNull", "PolyNull", "DefaultNotNull", "Nullness"];
    let found = text.is_none_or(|text| names.iter().any(|name| text.contains(name)));
    known.insert(path.clone(), found);
    found
}

fn callee_quiet(context: &Context, call: &Call) -> bool {
    let detail = &call.method.detail;
    declared(call).is_none()
        && detail.parameter_annotations.iter().all(|names| from_names(names.iter().map(String::as_str)).is_none())
        && detail.nullable_types.is_empty()
        && bounds_known(context, &call.declaring)
}

/// Whether an expression brings no fact into the graph where a call's argument or receiver takes part.
fn quiet(context: &Context, expression: Node, depth: usize) -> bool {
    if matches!(context.resolver.type_of(expression), Some(crate::java::types::model::Type::Primitive(_))) {
        return false;
    }
    match expression.kind() {
        "null_literal" | "this" | "object_creation_expression" | "array_creation_expression" | "true" | "false" | "string_literal" | "text_block" | "character_literal" => false,
        kind if kind.ends_with("_literal") && kind != "class_literal" => false,
        "identifier" => match context.resolver.binding(expression, context.text(expression)) {
            Some(Binding::Field(_, _, field)) => from_names(field.annotations.iter().map(String::as_str)).is_none() && !matches!(field.generic, crate::java::types::model::Type::Variable(_)),
            Some(Binding::Local(kind)) => {
                let plain = !matches!(kind, Some(crate::java::types::model::Type::Variable(_)) | None);
                plain && local_unannotated(context, expression)
            }
            None => false,
        },
        "method_invocation" => depth < 8 && call_quiet(context, expression, depth + 1),
        "parenthesized_expression" => named_children(expression).into_iter().find(|inner| !inner.kind().ends_with("comment")).is_some_and(|inner| quiet(context, inner, depth)),
        _ => false,
    }
}

fn local_unannotated(context: &Context, identifier: Node) -> bool {
    let Some(found) = super::super::vars::named(context, identifier) else { return false };
    let (super::super::vars::Named::Variable(at) | super::super::vars::Named::Other(at)) = found;
    let declaration = if at.kind() == "variable_declarator" { parent(at).unwrap_or(at) } else { at };
    let text = context.text(declaration.child_by_field_name("type").unwrap_or(declaration));
    from_names(declared_names(context.file, declaration)).is_none() && !text.contains('@')
}

/// A call whose own constraints stay empty: an unannotated callee, and quiet arguments and receiver.
fn call_quiet(context: &Context, call: Node, depth: usize) -> bool {
    let Some(resolved) = context.resolver.resolve_call(call) else { return false };
    let formals = &resolved.method.generic_parameters;
    let inferred = |at: usize| formals.get(at.min(formals.len().saturating_sub(1))).is_none_or(mentions_variable);
    callee_quiet(context, &resolved)
        && super::places::arguments(call).into_iter().enumerate().all(|(at, argument)| !inferred(at) || quiet(context, argument, depth))
        && call.child_by_field_name("object").is_none_or(|object| quiet(context, object, depth))
}

/// Whether a formal parameter type holds a type variable: only such parameters tie an argument to inference.
fn mentions_variable(kind: &Type) -> bool {
    match kind {
        Type::Variable(_) => true,
        Type::Class(_, arguments) => arguments.iter().any(mentions_variable),
        Type::Array(element) | Type::Bounded(_, element) => mentions_variable(element),
        Type::Primitive(_) | Type::Wildcard | Type::Null => false,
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
        "argument_list" => {
            let Some(outer) = parent(above).filter(|outer| outer.kind() == "method_invocation") else { return false };
            depth < 8 && call_quiet(context, outer, depth + 1) && context_quiet(context, outer, depth + 1)
        }
        "variable_declarator" => {
            let Some(declaration) = parent(above) else { return false };
            let written = declaration.child_by_field_name("type").map(|kind| context.text(kind)).unwrap_or_default();
            !written.contains('@') && from_names(declared_names(context.file, declaration)).is_none() && !type_variable(context, above)
        }
        "assignment_expression" | "return_statement" | "lambda_expression" => false,
        _ => true,
    }
}

fn type_variable(context: &Context, declarator: Node) -> bool {
    let Some(name) = declarator.child_by_field_name("name") else { return true };
    !matches!(context.resolver.binding(name, context.text(name)), Some(Binding::Local(Some(crate::java::types::model::Type::Class(..) | crate::java::types::model::Type::Array(_)))) | Some(Binding::Field(..)))
}

/// Whether Error Prone's inference has nothing to say about this call's result, so the assumed nullness stands.
pub fn empty(context: &Context, call: Node) -> bool {
    call_quiet(context, call, 0) && context_quiet(context, call, 0)
}
