//! Which types SpotBugs takes for mutable: arrays, and classes that declare or inherit a setter-like instance method.
//! Reads the SpotBugs view of the index: a class from an entry SpotBugs cannot load is not mutable, and a walk up
//! the superclasses stops at one. The engine also asks for a value the caller could copy (`copyable_value`).
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Type, flag, setter_name};

const IMMUTABLE_CLASSES: &[&str] = &[
    "java.lang.String",
    "java.lang.Class",
    "java.lang.ClassLoader",
    "java.io.File",
    "java.awt.Cursor",
    "java.awt.Font",
    "java.net.Inet4Address",
    "java.net.Inet6Address",
    "java.net.InetSocketAddress",
    "java.net.URI",
    "java.net.URL",
    "java.util.Locale",
    "java.util.regex.Pattern",
    "java.time.chrono.HijrahDate",
    "java.time.chrono.JapaneseDate",
    "java.time.chrono.MinguoDate",
    "java.time.chrono.ThaiBuddhistDate",
];
const IMMUTABLE_PACKAGES: &[&str] = &["java.math", "java.time"];
const IMMUTABLE_PREFIXES: &[&str] = &["com.google.common.collect.Immutable"];

/// JDK types with setters that are handles or collaborators, not values a caller could copy.
const SHARED_JDK_TYPES: &[&str] = &[
    "java.lang.Throwable",
    "java.lang.Thread",
    "java.util.concurrent.Future",
    "java.util.concurrent.Executor",
    "java.io.Closeable",
    "java.net.InetAddress",
];

fn jdk(name: &str) -> bool {
    ["java.", "javax.", "jdk.", "sun."]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

/// Whether the class offers a way to copy it: a public constructor taking its own type, `clone()`, or a `copy()` /
/// `copyOf(...)` method.
fn copyable(index: &TypeIndex, name: &str) -> bool {
    let own = Type::class(name);
    index
        .lineage(name)
        .iter()
        .filter_map(|class| index.get_seen(class))
        .any(|info| {
            info.methods.iter().any(|method| match method.name.as_str() {
                "<init>" => info.name == name && method.flags & flag::PUBLIC != 0 && method.parameters == [own.clone()],
                "clone" => method.parameters.is_empty() && info.name != "java.lang.Object",
                "copy" | "copyOf" => method.returns == own || method.returns.name() == name,
                _ => false,
            })
        })
}

/// Whether the type is a value the caller could copy, which is what the exposure patterns ask for: SpotBugs takes
/// any class with a setter-like method for one. The engine leaves out interfaces (but collections and maps, the JDK's
/// or a library's), JDK handles such as throwables, futures, threads, executors and streams, and other classes outside
/// the JDK that offer no copy route (#3781): services, entities and nested configuration beans are shared on purpose.
fn copyable_value(index: &TypeIndex, name: &str) -> bool {
    let Some(info) = index.get_seen(name) else { return false };
    let collection = index.is_subtype(name, "java.util.Collection") || index.is_subtype(name, "java.util.Map");
    if jdk(name) {
        return !SHARED_JDK_TYPES.iter().any(|shared| index.is_subtype(name, shared))
            && (!info.is_interface || collection);
    }
    collection || (!info.is_interface && copyable(index, name))
}

pub fn mutable(index: &TypeIndex, kind: &Type) -> bool {
    match kind {
        Type::Array(_) => true,
        Type::Class(name, _) => {
            let name = name.split('&').next().unwrap_or(name);
            mutable_class(index, name) && (!super::hardened() || copyable_value(index, name))
        }
        _ => false,
    }
}

fn mutable_class(index: &TypeIndex, name: &str) -> bool {
    if IMMUTABLE_CLASSES.contains(&name) || IMMUTABLE_PREFIXES.iter().any(|prefix| name.starts_with(prefix)) {
        return false;
    }
    let Some(info) = index.get_seen(name) else { return false };
    if IMMUTABLE_PACKAGES.contains(&info.package.as_str()) || info.flags & (flag::ENUM | flag::RECORD) != 0 {
        return false;
    }
    let mut current = Some(info);
    let mut steps = 0;
    while let Some(class) = current {
        if class.setter_like || bridged(index, class) {
            return true;
        }
        steps += 1;
        current = class
            .superclass
            .as_deref()
            .filter(|_| steps < 64)
            .and_then(|parent| index.get_seen(parent));
    }
    false
}

/// A setter-like method that returns its own class counts after all when it overrides one with another return
/// type: the compiler then adds a bridge method with that other return type.
fn bridged(index: &TypeIndex, class: &ClassInfo) -> bool {
    let own = Type::class(&class.name);
    let fluent: Vec<_> = class
        .methods
        .iter()
        .filter(|method| !method.is_static && setter_name(&method.name) && method.returns == own)
        .collect();
    if fluent.is_empty() {
        return false;
    }
    let mut seen = std::collections::HashSet::new();
    let mut open: Vec<&str> = class
        .superclass
        .iter()
        .chain(&class.interfaces)
        .map(String::as_str)
        .collect();
    while let Some(name) = open.pop() {
        let Some(above) = index.get_seen(name).filter(|_| seen.insert(name)) else {
            continue;
        };
        let differs = above.methods.iter().any(|base| {
            !base.is_static
                && fluent.iter().any(|method| {
                    method.name == base.name
                        && method.parameters.len() == base.parameters.len()
                        && method.returns != base.returns
                })
        });
        if differs {
            return true;
        }
        open.extend(above.superclass.iter().chain(&above.interfaces).map(String::as_str));
    }
    false
}
