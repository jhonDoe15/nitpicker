//! Which fields and method results SpotBugs takes as possibly null: the ones carrying `@CheckForNull` or an
//! annotation that is a nickname for it (an annotation class that itself carries `@CheckForNull`). A plain
//! `@Nullable` that is no such nickname says nothing to SpotBugs' null detector. All lookups use the SpotBugs view:
//! a mark, nickname or inherited mark on a class SpotBugs cannot load does not count.
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Field, Method, Type, flag};
use std::collections::HashMap;

fn flagged(index: &TypeIndex, class: &ClassInfo, flags: u32) -> bool {
    let nickname = |name: &String| {
        index
            .get_seen(name)
            .is_some_and(|annotation| annotation.flags & flag::CHECK_FOR_NULL != 0)
    };
    flags & flag::CHECK_FOR_NULL != 0
        || (flags & flag::MAYBE_CHECK_FOR_NULL != 0 && class.null_nicknames.iter().any(nickname))
}

pub fn field(index: &TypeIndex, class: &ClassInfo, field: &Field) -> bool {
    flagged(index, class, field.flags)
}

/// A method's result is marked on the method itself or on a method it overrides.
pub fn method(index: &TypeIndex, declaring: &str, method: &Method) -> bool {
    let same = |other: &Method| {
        other.name == method.name && other.parameters == method.parameters && other.is_static == method.is_static
    };
    let marked = |class: &str| {
        index.get_seen(class).is_some_and(|info| {
            info.methods
                .iter()
                .any(|other| same(other) && flagged(index, info, other.flags))
        })
    };
    if method.is_static || method.name == "<init>" {
        return marked(declaring);
    }
    marked(declaring) || index.lineage_seen(declaring).iter().any(|ancestor| marked(ancestor))
}

/// Annotations that make SpotBugs read a method's `null` result as meant: JSR-305 and SpotBugs `@Nullable`,
/// `@UnknownNullness`, and `@Nonnull(when = MAYBE | UNKNOWN | NEVER)`.
const ON_PURPOSE: &[&str] = &[
    "javax.annotation.Nullable",
    "edu.umd.cs.findbugs.annotations.Nullable",
    "edu.umd.cs.findbugs.annotations.UnknownNullness",
    crate::java::types::model::NONNULL_MAYBE,
];

/// Whether a method, or a method it overrides, carries one of `ON_PURPOSE`.
pub fn on_purpose(index: &TypeIndex, declaring: &str, method: &Method) -> bool {
    let same = |other: &Method| {
        other.name == method.name && other.parameters == method.parameters && other.is_static == method.is_static
    };
    let marked = |class: &str| {
        index.get_seen(class).is_some_and(|info| {
            info.methods.iter().any(|other| {
                same(other)
                    && other
                        .detail
                        .annotations
                        .iter()
                        .any(|name| ON_PURPOSE.contains(&name.as_str()))
            })
        })
    };
    if method.is_static || method.name == "<init>" {
        return marked(declaring);
    }
    marked(declaring) || index.lineage_seen(declaring).iter().any(|ancestor| marked(ancestor))
}

/// Annotations SpotBugs' null patterns read as "never null" on a parameter or a method's result, by full name. JSR-305
/// `@Nonnull` counts only without `when = MAYBE | UNKNOWN | NEVER` (written then as `NONNULL_MAYBE` beside it). Jakarta's
/// `@Nonnull` and JSpecify's `@NonNull` do not count.
const NONNULL: &[&str] = &[
    "javax.annotation.Nonnull",
    "edu.umd.cs.findbugs.annotations.NonNull",
    "org.jetbrains.annotations.NotNull",
    "lombok.NonNull",
    "androidx.annotation.NonNull",
    "android.support.annotation.NonNull",
    "org.checkerframework.checker.nullness.qual.NonNull",
    "org.eclipse.jdt.annotation.NonNull",
    "org.springframework.lang.NonNull",
];

/// Marks that say a value may be null, and so undo a default that makes every parameter or result non-null.
const MAY_BE_NULL: &[&str] = &[
    "javax.annotation.Nullable",
    "javax.annotation.CheckForNull",
    "edu.umd.cs.findbugs.annotations.Nullable",
    "edu.umd.cs.findbugs.annotations.CheckForNull",
    "edu.umd.cs.findbugs.annotations.UnknownNullness",
    "org.springframework.lang.Nullable",
    crate::java::types::model::NONNULL_MAYBE,
];

/// Defaults written on a class, an enclosing class or the package: (annotation, covers parameters, covers results).
const DEFAULTS: &[(&str, bool, bool)] = &[
    ("javax.annotation.ParametersAreNonnullByDefault", true, false),
    (
        "edu.umd.cs.findbugs.annotations.ReturnValuesAreNonnullByDefault",
        false,
        true,
    ),
    ("org.springframework.lang.NonNullApi", true, true),
];

/// Whether the annotations written on one parameter or method say "never null": a name of `NONNULL`, or a nickname
/// for JSR-305 `@Nonnull` (an annotation class carrying `@Nonnull` and `@TypeQualifierNickname`).
fn says_nonnull(index: &TypeIndex, written: &[String]) -> bool {
    if written
        .iter()
        .any(|name| name == crate::java::types::model::NONNULL_MAYBE)
    {
        return written
            .iter()
            .any(|name| name != "javax.annotation.Nonnull" && NONNULL.contains(&name.as_str()));
    }
    written.iter().any(|name| {
        NONNULL.contains(&name.as_str())
            || index.get_seen(name).is_some_and(|class| {
                let carries = |wanted: &str| class.class_annotations.iter().any(|name| name == wanted);
                carries("javax.annotation.Nonnull")
                    && carries("javax.annotation.meta.TypeQualifierNickname")
                    && !carries(crate::java::types::model::NONNULL_MAYBE)
            })
    })
}

fn says_maybe_null(written: &[String]) -> bool {
    written.iter().any(|name| MAY_BE_NULL.contains(&name.as_str()))
}

/// Whether a default covers the class, a class around it or its package: `results` picks result defaults over
/// parameter defaults. A local or anonymous class does not take the defaults of the classes around it.
fn by_default(index: &TypeIndex, declaring: &str, results: bool) -> bool {
    let wanted = if results {
        crate::java::types::model::DEFAULT_RESULTS
    } else {
        crate::java::types::model::DEFAULT_PARAMETERS
    };
    // A default of one's own: an annotation class carrying `@Nonnull` and `@TypeQualifierDefault` listing the element.
    let own_default = |name: &String| {
        index.get_seen(name).is_some_and(|class| {
            let carries = |mark: &str| class.class_annotations.iter().any(|name| name == mark);
            carries("javax.annotation.Nonnull") && !carries(crate::java::types::model::NONNULL_MAYBE) && carries(wanted)
        })
    };
    let covers = |info: &ClassInfo| {
        info.class_annotations.iter().any(|name| {
            DEFAULTS
                .iter()
                .any(|(default, parameters, returns)| default == name && if results { *returns } else { *parameters })
                || own_default(name)
        })
    };
    let Some(class) = index.get_seen(declaring) else {
        return false;
    };
    let package = class.package.clone();
    let mut name = declaring.to_string();
    while let Some(info) = index.get_seen(&name) {
        if covers(info) {
            return true;
        }
        match name.rsplit_once('.') {
            Some((_, simple)) if simple.starts_with(|first: char| first.is_ascii_digit()) => break,
            Some((outer, _)) if outer.len() > package.len() => name = outer.to_string(),
            _ => break,
        }
    }
    index.get_seen(&format!("{package}.package-info")).is_some_and(covers)
}

/// The methods of the classes above `declaring` that `method` overrides: same name, and parameters that are the
/// same once the type arguments `declaring` gives each class above are filled in.
fn overridden<'i>(index: &'i TypeIndex, declaring: &str, method: &Method) -> Vec<&'i Method> {
    let mut found = Vec::new();
    let Some(own) = index.get_seen(declaring) else {
        return found;
    };
    let bounds = own
        .type_parameters
        .iter()
        .map(|(name, bound)| (name.clone(), bound.clone()))
        .collect();
    let mut pending: Vec<(String, HashMap<String, Type>)> = vec![(declaring.to_string(), bounds)];
    let mut seen = vec![declaring.to_string()];
    while let Some((name, map)) = pending.pop() {
        let Some(info) = index.get_seen(&name) else { continue };
        if name != declaring {
            let matches = |other: &&Method| {
                other.name == method.name
                    && !other.is_static
                    && other.parameters.len() == method.parameters.len()
                    && (other.parameters == method.parameters
                        || other.generic_parameters.len() == method.parameters.len()
                            && other
                                .generic_parameters
                                .iter()
                                .zip(&method.parameters)
                                .all(|(generic, own)| generic.substitute(&map).erased() == *own))
            };
            found.extend(info.methods.iter().filter(matches));
        }
        let raw = info
            .superclass
            .iter()
            .chain(&info.interfaces)
            .map(|name| Type::class(name));
        for written in info.generic_supers.iter().cloned().chain(raw).collect::<Vec<_>>() {
            let Type::Class(above, arguments) = &written else {
                continue;
            };
            if seen.contains(above) {
                continue;
            }
            seen.push(above.clone());
            let parameters = index
                .get_seen(above)
                .map(|class| class.type_parameters.clone())
                .unwrap_or_default();
            let filled = parameters
                .iter()
                .zip(arguments)
                .map(|((variable, _), argument)| (variable.clone(), argument.substitute(&map)))
                .collect();
            pending.push((above.clone(), filled));
        }
    }
    found
}

/// A bit per parameter of a method that SpotBugs' null patterns take as never null, whatever the body does: marked
/// so on the method, on a method it overrides, or by a default of its class, an enclosing class or its package that
/// the parameter's own marks do not undo. A method with a variable number of parameters gets none.
pub fn nonnull_parameters(index: &TypeIndex, declaring: &str, method: &Method) -> u64 {
    if method.varargs {
        return 0;
    }
    let inherits = !method.is_static && method.name != "<init>";
    let defaulted = by_default(index, declaring, false);
    let above = if inherits {
        overridden(index, declaring, method)
    } else {
        Vec::new()
    };
    let mut bits = 0;
    for position in 0..method.parameters.len().min(64) {
        let written = method
            .detail
            .parameter_annotations
            .get(position)
            .map(Vec::as_slice)
            .unwrap_or_default();
        if says_maybe_null(written) {
            continue;
        }
        let own = says_nonnull(index, written) || defaulted;
        let inherited = inherits
            && above.iter().any(|other| {
                other
                    .detail
                    .parameter_annotations
                    .get(position)
                    .is_some_and(|written| says_nonnull(index, written))
            });
        if own || inherited {
            bits |= 1 << position;
        }
    }
    bits
}

/// Whether SpotBugs' null patterns take a method's result as never null, whatever the body does: marked so on the
/// method or on a method it overrides, or by a result default its own marks do not undo.
pub fn nonnull_result(index: &TypeIndex, declaring: &str, method: &Method) -> bool {
    if method.name == "<init>" {
        return false;
    }
    let written = &method.detail.annotations;
    if says_maybe_null(written) || self::method(index, declaring, method) {
        return false;
    }
    if says_nonnull(index, written) {
        return true;
    }
    if by_default(index, declaring, true) {
        return true;
    }
    !method.is_static
        && overridden(index, declaring, method)
            .iter()
            .any(|other| says_nonnull(index, &other.detail.annotations))
}
