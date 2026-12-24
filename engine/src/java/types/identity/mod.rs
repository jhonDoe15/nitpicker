//! Which classes compare by identity: `==` on them says what `equals` says.
use super::index::TypeIndex;
use super::model::{OBJECT, flag};

/// Deeper than any chain of sealed types in real code; stops a malformed cycle.
const DEPTH: usize = 1000;

fn declares_equals(index: &TypeIndex, class: &str) -> bool {
    index.lineage(class).iter().filter(|name| *name != OBJECT).any(|name| {
        index.get(name).is_some_and(|info| {
            info.methods.iter().any(|method| {
                method.name == "equals" && !method.is_static && method.parameters.len() == 1 && method.parameters[0].name() == OBJECT
            })
        })
    })
}

/// A class outside the JDK, or any type of the run's sources, that declares no `equals` and has no known subtype
/// declaring one: `Objects.equals` would compare identities too, so `==` says what the code means. A JDK type stays
/// reported, since a JDK subtype the index has not read may compare by value (`Number`, `CharSequence`).
fn identity_only(index: &TypeIndex, class: &str) -> bool {
    let jdk = ["java.", "javax.", "jdk.", "sun."].iter().any(|prefix| class.starts_with(prefix));
    (index.from_source(class) || !jdk) && !index.overridden_in_sources(class, "equals", 1)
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
    info.permitted.as_ref().is_some_and(|permitted| permitted.iter().all(|sub| within(index, sub, depth + 1)))
}
