//! What the type of a value or the shape of an expression alone says to FindSecBugs.
use crate::engine::source::{ancestor, children};
use crate::java::flow::cfg::unwrap;
use crate::java::types::model::Type;
use crate::java::types::scope::Resolver;
use tree_sitter::Node;

/// Types whose values a call cannot change.
const FIXED: &[&str] = &[
    "java.lang.String",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Boolean",
    "java.lang.Double",
    "java.lang.Float",
    "java.io.File",
    "java.math.BigDecimal",
    "java.math.BigInteger",
    "java.net.URI",
    "java.net.URL",
    "java.sql.Time",
    "java.time.Duration",
    "java.time.Instant",
    "java.time.LocalDate",
    "java.time.LocalDateTime",
    "java.time.LocalTime",
    "java.time.ZoneOffset",
    "java.util.Date",
    "java.util.Locale",
];

/// The types whose values FindSecBugs takes as safe when a field, a method or a cast gives them, measured by lab runs
/// over the public classes of the JDK. A parameter of such a type is still unknown, and so is a subclass.
const SAFE: &[&str] = &[
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
    "java.math.BigDecimal",
    "java.math.BigInteger",
    "java.sql.Time",
    "java.text.ChoiceFormat",
    "java.text.DateFormat",
    "java.text.DecimalFormat",
    "java.text.Format",
    "java.text.MessageFormat",
    "java.text.NumberFormat",
    "java.text.SimpleDateFormat",
    "java.time.Duration",
    "java.time.Instant",
    "java.time.LocalDate",
    "java.time.LocalDateTime",
    "java.time.LocalTime",
    "java.time.MonthDay",
    "java.time.OffsetDateTime",
    "java.time.OffsetTime",
    "java.time.Period",
    "java.time.Year",
    "java.time.YearMonth",
    "java.time.ZoneOffset",
    "java.time.ZonedDateTime",
    "java.util.Date",
];

/// Whether values of the type are safe wherever a field, a method or a cast gives them.
pub fn is_safe(kind: &Type) -> bool {
    matches!(kind, Type::Class(name, _) if SAFE.contains(&name.as_str()))
}

/// Whether javac casts what a call gives to a type of safe values: `Long id = ids.get(0)`.
pub fn cast_safe(resolver: &Resolver, node: Node) -> bool {
    unwrap(node).kind() == "method_invocation" && resolver.type_of(node).is_some_and(|kind| is_safe(&kind))
}

/// Whether a cast makes its value safe: one to a type of safe values that the value did not have before.
pub fn makes_safe(resolver: &Resolver, cast: Node) -> bool {
    let Some(value) = cast.child_by_field_name("value") else {
        return false;
    };
    let given = resolver.type_of(value);
    resolver
        .type_of(cast)
        .is_some_and(|kind| is_safe(&kind) && (cast_safe(resolver, value) || given.as_ref() != Some(&kind)))
}

/// Whether a name is that of a pattern of a type of safe values, which the match casts to: `value instanceof Long id`.
pub fn pattern_safe(resolver: &Resolver, name: Node) -> bool {
    resolver.type_of(name).is_some_and(|kind| is_safe(&kind))
}

/// Whether the variable of a `for` over a collection is safe: javac casts what the iterator gives. One over an array
/// takes the elements as they are.
pub fn iterates_safe(resolver: &Resolver, statement: Node) -> bool {
    let over = statement
        .child_by_field_name("value")
        .and_then(|value| resolver.type_of(value));
    let name = statement
        .child_by_field_name("name")
        .and_then(|name| resolver.type_of(name));
    !matches!(over, Some(Type::Array(_))) && name.is_some_and(|kind| is_safe(&kind))
}

/// Whether no call can change what a value of the type holds.
pub fn is_fixed(kind: &Type) -> bool {
    match kind {
        Type::Primitive(_) | Type::Null => true,
        Type::Class(name, _) => FIXED.contains(&name.as_str()),
        _ => false,
    }
}

/// The expression inside parentheses and casts: a cast object is still the same object.
pub fn unwrap_casts(node: Node) -> Node {
    let mut node = unwrap(node);
    while node.kind() == "cast_expression"
        && let Some(inner) = node.child_by_field_name("value")
    {
        node = unwrap(inner);
    }
    node
}

/// Whether an expression gives a number or a boolean: what boxing makes of it is safe, wherever the number comes from.
/// A boxed `char` keeps what the character is.
pub fn is_number(resolver: &Resolver, node: Node) -> bool {
    matches!(resolver.type_of(node), Some(Type::Primitive(name)) if name != "char" && name != "void")
}

/// Whether the braces of an array initializer hold objects, so that javac boxes the numbers in them.
pub fn holds_objects(braces: Node) -> bool {
    let holders = [
        "array_creation_expression",
        "local_variable_declaration",
        "field_declaration",
    ];
    let element = ancestor(braces, &holders)
        .and_then(|made| made.child_by_field_name("type"))
        .map(|kind| kind.child_by_field_name("element").unwrap_or(kind));
    element.is_some_and(|kind| !is_primitive(kind))
}

/// Whether a written type is a primitive one.
pub fn is_primitive(kind: Node) -> bool {
    matches!(kind.kind(), "integral_type" | "floating_point_type" | "boolean_type")
}

/// Whether FindSecBugs knows nothing about a new array: one of primitive values, or one made with more than one length.
/// Neither holds text, so the hardened engine takes both as what they hold.
pub fn opaque_array(node: Node) -> bool {
    if crate::java::spotbugs::hardened() {
        return false;
    }
    let holder = [
        "array_creation_expression",
        "local_variable_declaration",
        "field_declaration",
    ];
    let made = if node.kind() == holder[0] {
        Some(node)
    } else {
        ancestor(node, &holder)
    };
    made.is_some_and(|made| {
        let lengths = children(made)
            .iter()
            .filter(|part| part.kind() == "dimensions_expr")
            .count();
        lengths > 1
            || made
                .child_by_field_name("type")
                .map(|kind| kind.child_by_field_name("element").unwrap_or(kind))
                .is_some_and(is_primitive)
    })
}
