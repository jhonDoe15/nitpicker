//! `rows/`: the repository finders that load entities, and the rules on what is done with the rows:
//! `RowsChangedInMemory`, `EntityLoadedForOneColumn` and `EntityLoadedForExistence`. This file is `Rows.java`.
mod body;
mod lifecycle;
pub mod projections;
pub mod set_based;
mod uses;

use crate::java::bytecode::descriptor;
use crate::java::bytecode::pool::Member;
use crate::java::effects::classes::annotations::Annotated;
use crate::java::effects::classes::store::Loaded;
use crate::java::effects::flow::program::Program;
use regex::Regex;
use std::sync::{Arc, LazyLock};

static ELEMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\)L[A-Za-z0-9_/$]+<[+-]?L([A-Za-z0-9_/$]+)[;<]").expect("pattern"));
static REPOSITORY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Repository<L([A-Za-z0-9_/$]+);").expect("pattern"));
const FINDER_PREFIXES: &[&str] = &["find", "get", "read", "query", "search"];
const COLLECTIONS: &[&str] = &["java/util/Collection", "java/lang/Iterable"];
const ENTITY: &[&str] = &["Ljakarta/persistence/Entity;", "Ljavax/persistence/Entity;"];
const ASYNC: &[&str] = &[
    "reactor/core/publisher/Mono",
    "reactor/core/publisher/Flux",
    "java/util/concurrent/Future",
    "java/util/concurrent/CompletionStage",
    "java/util/stream/BaseStream",
    "org/springframework/data/domain/Slice",
];
const OBJECT: &str = "java/lang/Object";

/// Java's `\w`: an ASCII letter, digit or underscore.
pub(super) fn word(text: &str) -> bool {
    text.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// A name `<prefix>\p{Lu}\w*`: a prefix, an upper case letter, then word characters.
pub(super) fn accessor(name: &str, prefixes: &[&str]) -> bool {
    prefixes.iter().any(|prefix| {
        let mut rest = name.strip_prefix(prefix).unwrap_or("").chars();
        name.starts_with(prefix) && rest.next().is_some_and(char::is_uppercase_letter) && word(rest.as_str())
    })
}

trait UppercaseLetter {
    fn is_uppercase_letter(self) -> bool;
}

impl UppercaseLetter for char {
    /// Unicode general category `Lu`, which `\p{Lu}` matches.
    fn is_uppercase_letter(self) -> bool {
        static LU: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Lu}$").expect("pattern"));
        LU.is_match(self.encode_utf8(&mut [0; 4]))
    }
}

/// The class name a method returns, when it returns a class.
pub(super) fn returned(desc: &str) -> Option<&str> {
    descriptor::returns(desc).strip_prefix('L')?.strip_suffix(';')
}

pub(super) fn simple_name(kind: &str) -> &str {
    &kind[kind.rfind('/').map_or(0, |slash| slash + 1)..]
}

pub struct Rows<'a> {
    program: &'a Program,
}

impl<'a> Rows<'a> {
    pub fn new(program: &'a Program) -> Rows<'a> {
        Rows { program }
    }

    /// A repository query method by its name (`FINDER`: `(find|get|read|query|search)[A-Z]\w*|findAll`), or
    /// Kotlin's `findByIdOrNull`.
    pub fn finder(&self, call: &Member) -> bool {
        let extension =
            call.owner.starts_with("org/springframework/data/repository/") && &*call.name == "findByIdOrNull";
        let named = &*call.name == "findAll"
            || FINDER_PREFIXES.iter().any(|prefix| {
                let rest = call.name.strip_prefix(prefix).unwrap_or("");
                call.name.starts_with(prefix)
                    && rest.starts_with(|first: char| first.is_ascii_uppercase())
                    && word(rest)
            });
        extension || (self.program.kinds.is_repository(&call.owner) && named)
    }

    pub fn collection(&self, call: &Member) -> bool {
        let index = &self.program.index;
        returned(&call.desc).is_some_and(|result| {
            index.is_subtype_of_any(result, COLLECTIONS)
                && !index.is_subtype(result, "org/springframework/data/domain/Slice")
        })
    }

    pub fn single(&self, call: &Member) -> bool {
        let index = &self.program.index;
        returned(&call.desc).is_some_and(|kind| {
            !index.is_subtype_of_any(kind, COLLECTIONS) && !index.is_subtype_of_any(kind, ASYNC) && kind != OBJECT
        })
    }

    /// The entity class the rows of a finder are: from the generic signature of the method, the class it
    /// returns, or the repository's type argument.
    pub fn entity_of(&self, call: &Member) -> Option<Arc<Loaded>> {
        let declaration = self.program.declaration(&call.owner, &call.name, &call.desc);
        let signature = declaration
            .as_ref()
            .and_then(|(owner, method)| owner.method(*method).signature.clone());
        let found = signature
            .and_then(|signature| ELEMENT.captures(&signature).map(|found| found[1].to_string()))
            .or_else(|| self.concrete(&call.desc))
            .or_else(|| self.repository_entity(self.program.index.node(&call.owner), 0))?;
        let node = self.program.index.node(&found)?;
        self.persistent(node).then(|| node.clone())
    }

    fn concrete(&self, desc: &str) -> Option<String> {
        let index = &self.program.index;
        let kind = returned(desc).unwrap_or(OBJECT);
        let wrapper = kind == OBJECT
            || kind == "java/util/Optional"
            || index.is_subtype_of_any(kind, COLLECTIONS)
            || index.is_subtype_of_any(kind, ASYNC);
        (!wrapper).then(|| kind.to_string())
    }

    pub fn persistent(&self, node: &Loaded) -> bool {
        node.class.any_annotation(ENTITY).is_some()
    }

    fn repository_entity(&self, node: Option<&Arc<Loaded>>, depth: usize) -> Option<String> {
        let node = node.filter(|_| depth <= 4)?;
        let signature = node.class.signature.as_deref();
        if let Some(own) = signature.and_then(|signature| REPOSITORY.captures(signature)) {
            return Some(own[1].to_string());
        }
        let parents = node.class.interfaces.iter();
        parents
            .into_iter()
            .find_map(|parent| self.repository_entity(self.program.index.node(parent), depth + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::accessor;

    #[test]
    fn accessor_names() {
        assert!(accessor("getName", &["get", "is"]) && accessor("isÉte", &["get", "is"]));
        assert!(!accessor("getname", &["get"]) && !accessor("get", &["get"]) && !accessor("getA$b", &["get"]));
    }
}
