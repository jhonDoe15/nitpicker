const THROWABLE: [&str; 5] = [
    "fillInStackTrace",
    "initCause",
    "printStackTrace",
    "readResolve",
    "writeReplace",
];
const PARENTS: [(&str, &[&str]); 21] = [
    (
        "java/lang/Object",
        &["equals", "hashCode", "toString", "clone", "finalize"],
    ),
    ("java/lang/Record", &[]),
    ("java/lang/Enum", &[]),
    ("java/lang/Cloneable", &[]),
    (
        "java/io/Serializable",
        &[
            "readObject",
            "writeObject",
            "readObjectNoData",
            "readResolve",
            "writeReplace",
        ],
    ),
    ("java/lang/Exception", &THROWABLE),
    ("java/lang/RuntimeException", &THROWABLE),
    ("java/lang/Comparable", &["compareTo"]),
    ("java/util/Comparator", &["compare", "reversed", "thenComparing"]),
    ("java/lang/Runnable", &["run"]),
    ("java/util/concurrent/Callable", &["call"]),
    ("java/io/Closeable", &["close"]),
    ("java/lang/AutoCloseable", &["close"]),
    ("java/lang/Iterable", &["iterator", "forEach", "spliterator"]),
    ("java/util/function/Function", &["apply", "andThen", "compose"]),
    ("java/util/function/Supplier", &["get"]),
    ("java/util/function/Consumer", &["accept", "andThen"]),
    (
        "org/springframework/beans/factory/InitializingBean",
        &["afterPropertiesSet"],
    ),
    ("org/springframework/beans/factory/DisposableBean", &["destroy"]),
    (
        "org/springframework/context/ApplicationContextAware",
        &["setApplicationContext"],
    ),
    ("org/springframework/context/EnvironmentAware", &["setEnvironment"]),
];
const CALLED_BY_NAME: [&str; 16] = [
    "main",
    "premain",
    "agentmain",
    "close",
    "shutdown",
    "values",
    "valueOf",
    "of",
    "from",
    "fromString",
    "provider",
    "handleMessage",
    "beforeMarshal",
    "afterMarshal",
    "beforeUnmarshal",
    "afterUnmarshal",
];
const HARMLESS_ON_TYPES: [&str; 17] = [
    "java/lang/Deprecated",
    "java/lang/FunctionalInterface",
    "org/springframework/stereotype/Component",
    "org/springframework/stereotype/Service",
    "org/springframework/stereotype/Repository",
    "org/springframework/stereotype/Controller",
    "org/springframework/web/bind/annotation/RestController",
    "org/springframework/web/bind/annotation/RequestMapping",
    "org/springframework/context/annotation/Configuration",
    "org/springframework/context/annotation/Lazy",
    "org/springframework/context/annotation/Primary",
    "org/springframework/context/annotation/Scope",
    "org/springframework/core/annotation/Order",
    "org/springframework/transaction/annotation/Transactional",
    "org/springframework/validation/annotation/Validated",
    "javax/inject/Singleton",
    "jakarta/inject/Singleton",
];
const HARMLESS_ON_METHODS: [&str; 4] = [
    "java/lang/Deprecated",
    "java/lang/SafeVarargs",
    "org/springframework/transaction/annotation/Transactional",
    "org/springframework/scheduling/annotation/Async",
];
const DOCUMENTING: [&str; 6] = [
    "org/jspecify/annotations/",
    "org/jetbrains/annotations/",
    "org/springframework/lang/",
    "com/google/errorprone/annotations/",
    "com/google/common/annotations/",
    "edu/umd/cs/findbugs/annotations/",
];
const BRIDGES: [&str; 7] = [
    "py4j/",
    "javafx/fxml/",
    "javax/management/",
    "javax/script/",
    "org/graalvm/polyglot/",
    "org/mozilla/javascript/",
    "groovy/lang/Binding",
];
const KEEPS: [&str; 5] = ["Keep", "DoNotCall", "UsedImplicitly", "UsedByReflection", "ForOverride"];
const NULLNESS: [&str; 5] = ["Nullable", "Nonnull", "NonNull", "NotNull", "CheckForNull"];

fn documents(annotation: &str) -> bool {
    let simple = annotation.rsplit(['/', '$']).next().unwrap_or(annotation);
    let is_documenting = DOCUMENTING.iter().any(|package| annotation.starts_with(package));
    !KEEPS.contains(&simple) && (NULLNESS.contains(&simple) || is_documenting)
}

pub fn harmless_on_type(annotation: &str) -> bool {
    HARMLESS_ON_TYPES.contains(&annotation) || documents(annotation)
}

pub fn harmless_on_method(annotation: &str) -> bool {
    HARMLESS_ON_METHODS.contains(&annotation) || documents(annotation)
}

pub fn may_declare(parent: &str, method: &str) -> bool {
    PARENTS
        .iter()
        .find(|(name, _)| *name == parent)
        .is_none_or(|(_, declared)| declared.contains(&method))
}

pub fn calls_by_reflection(outside: &str) -> bool {
    BRIDGES.iter().any(|bridge| outside.starts_with(bridge))
}

pub fn is_management_interface(name: &str) -> bool {
    name.ends_with("MBean") || name.ends_with("MXBean")
}

pub fn called_by_name(method: &str, parameters: usize, has_field: impl Fn(&str) -> bool) -> bool {
    let property = |prefix: &str| {
        let rest = method.strip_prefix(prefix);
        rest.is_some_and(|rest| has_field(rest) || rest.starts_with(|letter: char| !letter.is_lowercase()))
    };
    let copies = |rest: &str| {
        let mut letters = rest.chars();
        letters
            .next()
            .is_some_and(|first| has_field(&format!("{}{}", first.to_lowercase(), letters.as_str())))
    };
    CALLED_BY_NAME.contains(&method)
        || (parameters == 0 && (property("get") || property("is")))
        || (parameters == 1 && (property("set") || method.strip_prefix("with").is_some_and(copies)))
        || (parameters == 0 && has_field(method))
}
