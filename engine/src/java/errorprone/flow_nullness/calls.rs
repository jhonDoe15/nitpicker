//! What Error Prone's nullness propagation knows about calls (`NullnessPropagationTransfer`, `NullnessAnnotations`): the
//! nullness a result is declared or assumed to have, and the arguments a call proves non-null or null.
use super::super::Context;
use super::Nullness;
use crate::engine::source::{children, named_children};
use crate::java::types::expr::Call;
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
                || matches!(
                    name,
                    "CheckForNull" | "PolyNull" | "MonotonicNonNull" | "MonotonicNonNullDecl"
                )
                || matches!(
                    name,
                    "ProtoMethodMayReturnNull" | "ProtoMethodAcceptsNullParameter" | "ProtoPassThroughNullness"
                );
            let non_null =
                matches!(bare, "NonNull" | "NonNullDecl" | "NonNullType") || matches!(name, "NotNull" | "Nonnull");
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
        for part in children(written)
            .into_iter()
            .filter(|part| annotation(*part) || part.kind() == "dimensions")
        {
            let found = if part.kind() == "dimensions" {
                children(part).into_iter().filter(|inner| annotation(*inner)).collect()
            } else {
                vec![part]
            };
            names.extend(
                found
                    .into_iter()
                    .filter_map(|found| found.child_by_field_name("name"))
                    .map(|name| file.text_of(name)),
            );
        }
        kind = (written.kind() == "annotated_type")
            .then(|| named_children(written).into_iter().find(|part| !annotation(*part)))
            .flatten();
    }
    names
}

/// The annotations on a cast's own type, as javac places them: a leading annotation of an array type belongs to its
/// element, the outermost array is the first group of dimensions, and an intersection type carries none.
pub fn cast_names<'f>(file: &'f crate::engine::source::SourceFile, cast: Node) -> Vec<&'f str> {
    let mut cursor = cast.walk();
    let written: Vec<Node> = cast.children_by_field_name("type", &mut cursor).collect();
    let annotation = |part: &Node| matches!(part.kind(), "marker_annotation" | "annotation");
    let mut names = Vec::new();
    let mut at = match written.as_slice() {
        [only] => Some(*only),
        _ => None,
    };
    while let Some(kind) = at {
        at = None;
        let parts = children(kind);
        let own: Vec<Node> = match kind.kind() {
            "annotated_type" => {
                let inner = parts.iter().copied().find(|part| !annotation(part));
                at = inner;
                if inner.is_some_and(|inner| inner.kind() == "array_type") {
                    Vec::new()
                } else {
                    parts.into_iter().filter(annotation).collect()
                }
            }
            "array_type" => kind
                .child_by_field_name("dimensions")
                .map(|dimensions| {
                    children(dimensions)
                        .into_iter()
                        .take_while(|part| part.kind() != "[")
                        .filter(annotation)
                        .collect()
                })
                .unwrap_or_default(),
            "scoped_type_identifier" => parts.into_iter().filter(annotation).collect(),
            "generic_type" => {
                at = parts.first().copied();
                Vec::new()
            }
            _ => Vec::new(),
        };
        names.extend(
            own.into_iter()
                .filter_map(|found| found.child_by_field_name("name"))
                .map(|name| file.text_of(name)),
        );
    }
    names
}

/// `fromAnnotationsOn(methodSymbol)`: what the method's result type and then the method itself are annotated with.
pub fn declared(call: &Call) -> Option<Nullness> {
    let detail = &call.method.detail;
    from_names(detail.result_marks.iter().map(String::as_str))
        .or_else(|| from_names(detail.annotations.iter().map(String::as_str)))
}

const NON_NULL_CLASSES: [&str; 9] = [
    "com.google.common.base.Optional",
    "com.google.common.base.Preconditions",
    "com.google.common.base.Verify",
    "java.lang.String",
    "java.math.BigInteger",
    "java.math.BigDecimal",
    "com.google.common.primitives.UnsignedInteger",
    "com.google.common.primitives.UnsignedLong",
    "java.util.Objects",
];
const VALUE_OF: [&str; 10] = [
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Enum",
    "java.lang.String",
];
const NON_NULL_METHODS: [(&str, &str); 5] = [
    ("com.google.common.io.Files", "toString"),
    ("java.lang.Class", "getName"),
    ("java.lang.Class", "getSimpleName"),
    ("java.lang.Class", "forName"),
    ("java.nio.charset.Charset", "forName"),
];

/// `ReturnValueIsNonNull`: the methods whose result Error Prone assumes is never null.
pub fn assumed_non_null(index: &crate::java::types::index::TypeIndex, call: &Call) -> bool {
    let (class, method) = (call.declaring.as_str(), call.method.name.as_str());
    (method == "valueOf" && VALUE_OF.contains(&class))
        || matches!(call.method.returns, Type::Primitive(_))
        || (method.starts_with("get")
            && call.method.parameters.is_empty()
            && !call.method.is_static
            && index.is_subtype(class, "com.google.protobuf.AbstractMessageLite"))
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
    arguments == 0
        && call.method.is_abstract
        && class.is_some_and(|class| {
            !class.is_interface
                && class
                    .class_annotations
                    .iter()
                    .any(|name| name == "com.google.auto.value.AutoValue")
        })
}

/// The argument positions a call proves non-null once it returns (`REQUIRED_NON_NULL_PARAMETERS`); a negative position
/// counts from the end.
pub fn required(call: &Call) -> Option<i64> {
    match (call.declaring.as_str(), call.method.name.as_str()) {
        ("java.util.Objects", "requireNonNull")
        | ("com.google.common.base.Preconditions", "checkNotNull")
        | ("com.google.common.base.Verify", "verifyNotNull") => Some(0),
        ("junit.framework.Assert" | "org.junit.Assert", "assertNotNull") => Some(-1),
        _ => None,
    }
}

/// What a boolean call proves about its first argument when it returns true and when it returns false
/// (`NULL_IMPLIES_TRUE_PARAMETERS`, `NONNULL_IFF_TRUE_PARAMETERS`, `NULL_IFF_TRUE_PARAMETERS`).
pub fn conditional(call: &Call) -> (Option<Nullness>, Option<Nullness>) {
    match (call.declaring.as_str(), call.method.name.as_str()) {
        ("com.google.common.base.Strings", "isNullOrEmpty") | ("android.text.TextUtils", "isEmpty") => {
            (None, Some(Nullness::NonNull))
        }
        ("java.util.Objects", "nonNull") => (Some(Nullness::NonNull), Some(Nullness::Null)),
        ("java.util.Objects", "isNull") => (Some(Nullness::Null), Some(Nullness::NonNull)),
        _ => (None, None),
    }
}

/// Whether a resolved call's name is one the tables above know, so an unresolved call by that name leaves them unsure.
pub fn tabled_name(name: &str) -> bool {
    matches!(
        name,
        "requireNonNull"
            | "checkNotNull"
            | "verifyNotNull"
            | "assertNotNull"
            | "isNullOrEmpty"
            | "isEmpty"
            | "nonNull"
            | "isNull"
            | "equals"
    )
}

/// A call of a signature-polymorphic method (`MethodHandle.invoke` and `invokeExact`, the access methods of
/// `VarHandle`) under a cast to a primitive type: javac gives the call the cast's type, so its value is non-null.
pub fn primitive_polymorphic(call: &Call, node: Node) -> bool {
    let polymorphic = match call.declaring.as_str() {
        "java.lang.invoke.MethodHandle" => matches!(call.method.name.as_str(), "invoke" | "invokeExact"),
        "java.lang.invoke.VarHandle" => call.method.varargs,
        _ => false,
    };
    let mut place = node;
    while let Some(around) =
        crate::engine::source::parent(place).filter(|around| around.kind() == "parenthesized_expression")
    {
        place = around;
    }
    let cast = crate::engine::source::parent(place)
        .filter(|around| around.kind() == "cast_expression" && around.child_by_field_name("value") == Some(place));
    let primitive = cast
        .and_then(|cast| cast.child_by_field_name("type"))
        .is_some_and(|kind| matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type"));
    polymorphic && primitive
}
