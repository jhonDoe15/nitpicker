//! URF_UNREAD_FIELD and URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD, measured on test code: an instance field that is not
//! final, that the run stores into and never loads (`this.f = this.f` does not count as a load; `o.f = o.f` does).
//! A static or final field is priority 3, and so is any field of a class whose `Class` object the run names (a class
//! literal, `Class.forName` with a constant name, or an `assert`, which names the outermost class), so `-medium`
//! hides them. A class that is serializable (but for a field named `serialVersionUID`), or that declares a native
//! method, is skipped, and so is a field whose name starts with `_`, or that carries an annotation of a framework
//! that reads fields itself (`framework_read`). Public and protected fields take the second pattern. The finding sits
//! on the first store SpotBugs meets: classes in visiting order, a class's methods in the order javac writes them.
use super::super::order::Visits;
use super::Write;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, Field, flag};
use std::collections::HashSet;

pub const UNREAD: &str = "URF_UNREAD_FIELD";
pub const UNREAD_OPEN: &str = "URF_UNREAD_PUBLIC_OR_PROTECTED_FIELD";

const NATIVE: u16 = 0x100;

/// Starts of the full names of annotations that make SpotBugs 4.9.8 take a field as read by a framework, as measured
/// on test code: these match without a dot after them (`javax.persistence2.Column` matches too).
const FRAMEWORK_PREFIXES: &[&str] = &[
    "javax.persistence",
    "jakarta.persistence",
    "javax.ejb",
    "jakarta.ejb",
    "org.springframework.beans.factory.annotation",
    "javax.annotation.",
    "jakarta.annotation.",
];

/// Annotations SpotBugs matches by their full name: Gson's field name and JAXB's element, attribute and value. Other
/// annotations of those packages (`@Expose`, `@XmlTransient`, `@XmlElementRef`) and Jackson's do not count.
const FRAMEWORK_NAMES: &[&str] = &[
    "com.google.gson.annotations.SerializedName",
    "javax.xml.bind.annotation.XmlElement",
    "javax.xml.bind.annotation.XmlAttribute",
    "javax.xml.bind.annotation.XmlValue",
    "jakarta.xml.bind.annotation.XmlElement",
    "jakarta.xml.bind.annotation.XmlAttribute",
    "jakarta.xml.bind.annotation.XmlValue",
];

/// Annotations with `@Retention(SOURCE)` that the lists above would match, for when the class path does not say:
/// javac keeps no trace of them, so SpotBugs, reading class files, never sees them.
const SOURCE_ONLY: &[&str] = &[
    "javax.annotation.Generated",
    "jakarta.annotation.Generated",
    "javax.annotation.processing.Generated",
];

/// Whether the class file keeps an annotation.
pub fn kept(index: &TypeIndex, name: &str) -> bool {
    !SOURCE_ONLY.contains(&name)
        && index
            .get(name)
            .is_none_or(|info| info.flags & flag::SOURCE_RETENTION == 0)
}

/// Whether SpotBugs leaves the fields of a class alone because native code may use them.
pub fn native(info: &ClassInfo) -> bool {
    info.methods.iter().any(|method| method.detail.access & NATIVE != 0)
}

/// Whether an annotation of the field makes SpotBugs take it as read by a framework: one named above, or one whose
/// simple name starts with `Inject`, in any package; not one javac drops (`@Retention(SOURCE)`).
fn framework_read(index: &TypeIndex, annotations: &[String]) -> bool {
    annotations.iter().filter(|name| kept(index, name)).any(|name| {
        let simple = name.rsplit(['.', '$']).next().unwrap_or(name);
        FRAMEWORK_NAMES.contains(&name.as_str())
            || FRAMEWORK_PREFIXES.iter().any(|prefix| name.starts_with(prefix))
            || simple.starts_with("Inject")
    })
}

/// The pattern an unread field takes at priority 2, if it is one.
pub fn unread(
    index: &TypeIndex,
    literals: &HashSet<String>,
    info: &ClassInfo,
    declared: &Field,
    accesses: &[Write],
) -> Option<&'static str> {
    let is = |bit: u32| declared.flags & bit != 0;
    let loaded = accesses.iter().any(|access| !access.store && !access.copy);
    let stored = accesses.iter().any(|access| access.store && !access.copy);
    if is(flag::STATIC | flag::FINAL)
        || declared.name.starts_with('_')
        || !stored
        || loaded
        || framework_read(index, &declared.annotations)
    {
        return None;
    }
    if native(info)
        || literals.contains(&info.name)
        // SpotBugs skips a Serializable class only when it can see the ancestor; the complete guard stays on the full
        // view.
        || (declared.name != "serialVersionUID"
            && index.is_subtype_seen(&info.name, "java.io.Serializable"))
        || !index.complete(&info.name)
    {
        return None;
    }
    Some(if is(flag::PUBLIC | flag::PROTECTED) {
        UNREAD_OPEN
    } else {
        UNREAD
    })
}

/// The store SpotBugs meets first.
pub fn first_store(accesses: &[Write], visits: &Visits) -> Option<Write> {
    first(accesses.iter().filter(|access| access.store), visits)
}

/// The access SpotBugs meets first.
pub fn first<'w>(accesses: impl Iterator<Item = &'w Write>, visits: &Visits) -> Option<Write> {
    let rank = |write: &Write| {
        (
            visits.rank(&write.by).unwrap_or((true, u32::MAX)),
            write.code,
            write.file.clone(),
        )
    };
    accesses.min_by_key(|write| rank(write)).cloned()
}

pub fn message(rule: &str, name: &str) -> String {
    if rule == UNREAD_OPEN {
        format!("Unread public/protected field: {name}")
    } else {
        format!("Unread field: {name}")
    }
}
