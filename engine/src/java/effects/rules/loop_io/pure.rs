//! The JDK and Kotlin library packages whose calls do no I/O, for `IoCallInLoop`'s helper check.
const PURE: &[&str] = &[
    "java/lang/",
    "java/util/",
    "java/time/",
    "java/math/",
    "java/text/",
    "kotlin/",
    "kotlinx/collections/",
];
const NOT_PURE: &[&str] = &[
    "java/lang/reflect/",
    "java/lang/invoke/",
    "java/lang/Process",
    "java/lang/Runtime",
    "java/lang/ClassLoader",
    "java/lang/Thread",
    "java/lang/System",
    "java/util/concurrent/",
    "java/util/ServiceLoader",
    "java/util/logging/",
    "java/util/prefs/",
    "java/util/zip/",
    "java/util/jar/",
    "java/util/Scanner",
    "java/util/Formatter",
    "java/util/Properties",
    "java/util/ResourceBundle",
    "kotlin/io/",
    "kotlin/concurrent/",
    "kotlin/coroutines/",
    "kotlin/reflect/",
];

pub fn pure_library(owner: &str) -> bool {
    let held = |list: &[&str]| list.iter().any(|prefix| owner.starts_with(prefix));
    let atomic = owner.starts_with("java/util/concurrent/atomic/") || owner.ends_with("/ConcurrentHashMap");
    held(PURE) && (atomic || !held(NOT_PURE))
}
