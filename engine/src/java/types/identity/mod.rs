//! Which classes compare by identity: `==` on them says what `equals` says.
use super::index::TypeIndex;
use super::model::{ClassInfo, OBJECT, flag};

/// Deeper than any chain of sealed types in real code; stops a malformed cycle.
const DEPTH: usize = 1000;

fn has_equals(info: &ClassInfo) -> bool {
    info.methods.iter().any(|method| {
        method.name == "equals"
            && !method.is_static
            && method.parameters.len() == 1
            && method.parameters[0].name() == OBJECT
    })
}

fn declares_equals(index: &TypeIndex, class: &str) -> bool {
    index
        .lineage(class)
        .iter()
        .filter(|name| *name != OBJECT)
        .any(|name| index.get(name).is_some_and(|info| has_equals(info)))
}

/// Whether the class or a class it extends declares `equals`. An interface that repeats the declaration
/// (`Comparator`) gives its implementations no value equality.
pub fn inherits_equals(index: &TypeIndex, class: &str) -> bool {
    let lineage = index.lineage(class);
    lineage.iter().filter(|name| *name != OBJECT).any(|name| {
        index
            .get(name)
            .is_some_and(|info| !info.is_interface && has_equals(info))
    })
}

/// Whether the index knows the class and everything it extends or implements, so no `equals` is out of its sight.
pub fn fully_known(index: &TypeIndex, class: &str) -> bool {
    index.lineage(class).iter().all(|name| index.get(name).is_some())
}

/// A class outside the JDK, or any type of the run's sources, that declares no `equals` and has no known subtype
/// declaring or inheriting one: `Objects.equals` would compare identities too, so `==` says what the code means. A JDK type stays
/// reported, since a JDK subtype the index has not read may compare by value (`Number`, `CharSequence`).
fn identity_only(index: &TypeIndex, class: &str) -> bool {
    let jdk = ["java.", "javax.", "jdk.", "sun."]
        .iter()
        .any(|prefix| class.starts_with(prefix));
    (index.from_source(class) || !jdk)
        && !index.overridden_in_sources(class, "equals", 1)
        && !index.compared_by_value_in_sources(class)
}

/// Whether two values of the class are equal only when they are the same object, as far as the index can tell. An
/// intersection type and a class the index does not know are not taken as such.
pub fn compares_identity(index: &TypeIndex, class: &str) -> bool {
    within(index, class, 0)
}

fn within(index: &TypeIndex, class: &str, depth: usize) -> bool {
    if depth > DEPTH || class.contains('&') {
        return false;
    }
    if index.is_subtype(class, "java.lang.Enum") {
        return true;
    }
    if declares_equals(index, class) {
        return false;
    }
    let Some(info) = index.get(class) else { return false };
    if info.flags & flag::FINAL != 0 || identity_only(index, class) {
        return true;
    }
    info.permitted
        .as_ref()
        .is_some_and(|permitted| permitted.iter().all(|sub| within(index, sub, depth + 1)))
}
