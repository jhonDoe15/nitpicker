//! The methods whose result ReturnValueIgnored wants used: Error Prone's `SPECIALIZED_MATCHER`.
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{Method, Type};

const SAME_TYPE: [&str; 3] = ["java.math.BigInteger", "java.math.BigDecimal", "java.nio.file.Path"];
const BOXES: [&str; 8] = [
    "java.lang.Boolean",
    "java.lang.Byte",
    "java.lang.Character",
    "java.lang.Double",
    "java.lang.Float",
    "java.lang.Integer",
    "java.lang.Long",
    "java.lang.Short",
];
const OBJECTS_ALLOWED: [&str; 6] = [
    "checkFromIndexSize",
    "checkFromToIndex",
    "checkIndex",
    "requireNonNull",
    "requireNonNullElse",
    "requireNonNullElseGet",
];
const EXACT_ANY: [&str; 7] = [
    "java.lang.CharSequence",
    "java.util.stream.Collector",
    "java.util.stream.Collectors",
    "java.lang.Enum",
    "java.util.Optional",
    "java.lang.String",
    "java.util.concurrent.TimeUnit",
];

fn parameters(method: &Method, names: &[&str]) -> bool {
    method.parameters.len() == names.len()
        && method
            .parameters
            .iter()
            .zip(names)
            .all(|(kind, name)| kind.name() == *name)
}

fn parsing(method: &Method, receiver: &str) -> bool {
    let name = method.name.as_str();
    if !method.is_static {
        return false;
    }
    (receiver == "java.lang.Character" && matches!(name, "toChars" | "codePointCount"))
        || name == "decode"
        || (name.starts_with("parse") && name[5..].chars().all(|letter| ('A'..='z').contains(&letter)))
        || (name == "valueOf"
            && (parameters(method, &["java.lang.String"]) || parameters(method, &["java.lang.String", "int"])))
}

/// `java.time` methods that may be called for their checks or their builders.
fn time_allowed(method: &Method, receiver: &str) -> bool {
    let name = method.name.as_str();
    let on = |classes: [&str; 2]| classes.contains(&receiver);
    name == "parse"
        || (method.is_static && matches!(name, "of" | "from"))
        || (method.is_static && name == "ofOffset" && on(["java.time.ZoneId", "org.threeten.bp.ZoneId"]))
        || (!method.is_static
            && on([
                "java.time.format.DateTimeFormatterBuilder",
                "org.threeten.bp.format.DateTimeFormatterBuilder",
            ])
            && ["append", "parse", "pad", "optional"]
                .iter()
                .any(|start| name.starts_with(start)))
        || (!method.is_static
            && on(["java.time.temporal.ChronoField", "org.threeten.bp.temporal.ChronoField"])
            && matches!(name, "checkValidIntValue" | "checkValidValue"))
        || (!method.is_static
            && on(["java.time.temporal.ValueRange", "org.threeten.bp.temporal.ValueRange"])
            && name == "checkValidValue")
}

fn is_inside(package: &str, above: &str) -> bool {
    package
        .strip_prefix(above)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// A method of a class whose every method, or every one but those listed, is there for its result.
fn from_class(receiver: &str, method: &Method) -> bool {
    let name = method.name.as_str();
    match receiver {
        "java.util.Arrays" | "java.util.Map.Entry" if method.is_static => true,
        "java.util.Map" if method.is_static => matches!(name, "of" | "copyOf" | "entry" | "ofEntries"),
        "java.util.Objects" if method.is_static => !OBJECTS_ALLOWED.contains(&name),
        "java.lang.Class" => name != if method.is_static { "forName" } else { "getMethod" },
        _ if SAME_TYPE.contains(&receiver) => {
            method.returns.name() == receiver && !matches!(method.returns, Type::Primitive(_))
        }
        _ => EXACT_ANY.contains(&receiver) || BOXES.contains(&receiver) && !parsing(method, receiver),
    }
}

/// A public method of `java.time` or its backport, outside their own packages.
fn from_time(receiver: &str, package: &str, method: &Method, file_package: &str) -> bool {
    let packages = ["java.time", "org.threeten.bp"];
    packages.iter().any(|time| package.starts_with(time))
        && !packages.iter().any(|time| is_inside(file_package, time))
        && method.detail.access & 1 != 0
        && !time_allowed(method, receiver)
}

/// The instance methods of these types and of their subtypes that only answer a question.
fn is_question(above: &str, method: &Method) -> bool {
    let name = method.name.as_str();
    let none = method.parameters.is_empty();
    match above {
        "java.util.Collection" => match name {
            "contains" => parameters(method, &["java.lang.Object"]),
            "containsAll" => parameters(method, &["java.util.Collection"]),
            "isEmpty" | "size" | "stream" => none,
            "toArray" => none || parameters(method, &["java.util.function.IntFunction"]),
            _ => false,
        },
        "java.util.Map" => match name {
            "containsKey" | "containsValue" => parameters(method, &["java.lang.Object"]),
            _ => matches!(name, "isEmpty" | "size" | "entrySet" | "keySet" | "values"),
        },
        "java.lang.Iterable" => matches!(name, "iterator" | "spliterator") && none,
        "java.util.Iterator" => name == "hasNext" && none,
        "org.joda.time.ReadableInstant" | "org.joda.time.ReadableDuration" => name == "getMillis" && none,
        "java.util.Map.Entry" => matches!(name, "getKey" | "getValue"),
        "com.google.protobuf.MessageLite.Builder" => matches!(name, "build" | "buildPartial"),
        "java.lang.Throwable" => matches!(
            name,
            "getCause" | "getLocalizedMessage" | "getMessage" | "getStackTrace" | "getSuppressed"
        ),
        _ => above == "java.util.stream.BaseStream",
    }
}

const ASKED: [&str; 10] = [
    "java.util.Collection",
    "java.lang.Iterable",
    "java.util.Iterator",
    "org.joda.time.ReadableInstant",
    "org.joda.time.ReadableDuration",
    "java.util.Map.Entry",
    "java.util.Map",
    "com.google.protobuf.MessageLite.Builder",
    "java.util.stream.BaseStream",
    "java.lang.Throwable",
];

/// Whether the method, called on a value of the type `receiver` and declared in a class of the package
/// `package`, is one whose result must be used. `file_package` is the package of the file that makes the call.
pub fn expected(index: &TypeIndex, receiver: &str, package: &str, method: &Method, file_package: &str) -> bool {
    if package == "java.util.function"
        || from_class(receiver, method)
        || from_time(receiver, package, method, file_package)
    {
        return true;
    }
    let name = method.name.as_str();
    if method.is_static {
        return name == "newBuilder" && index.is_subtype(receiver, "com.google.protobuf.MessageLite");
    }
    let of_object = match name {
        "getClass" | "hashCode" | "clone" | "toString" => method.parameters.is_empty(),
        "equals" => parameters(method, &["java.lang.Object"]),
        _ => false,
    };
    of_object
        || ASKED
            .iter()
            .any(|above| is_question(above, method) && index.is_subtype(receiver, above))
}
