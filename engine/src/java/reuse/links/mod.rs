//! What the names in the Java and Kotlin files of a project stand for: which file declares each type and member, what a
//! file reads by its imports and its package, and what each definition depends on.
mod aliases;
mod bindings;
mod keys;
#[cfg(test)]
mod tests;
mod uses;

pub use aliases::Reexport;
pub use bindings::Bindings;
pub use keys::definition_key;
pub use uses::imports_of;

use super::definitions::Definitions;
use crate::java::tokens::{Kind, Token};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

const JVM_NAME: [&str; 5] = ["@", "file", ":", "JvmName", "("];
const COMPANION: &str = "Companion";

pub struct Entry<'e> {
    pub file: &'e str,
    /// The folder of the build module the file belongs to.
    pub module: &'e str,
    pub parsed: Definitions<'e>,
}

/// A file that declares a name.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place<'e> {
    file: &'e str,
    module: &'e str,
    is_type: bool,
}

/// What a name of a file stands for in another one.
#[derive(Clone, Debug, PartialEq)]
pub struct Target<'e> {
    pub file: &'e str,
    pub name: Cow<'e, str>,
    pub alias: Option<&'e str>,
    pub is_type: bool,
}

type Places<'e> = HashMap<Cow<'e, str>, Vec<Place<'e>>>;

/// What the files of the project declare.
#[derive(Default)]
pub struct Index<'e> {
    types: HashMap<String, Vec<Place<'e>>>,
    packages: HashMap<&'e str, Places<'e>>,
    /// The static members of each type, by the file and the name of the type.
    members: HashMap<(&'e str, &'e str), HashSet<&'e str>>,
    /// What the names of all packages start with.
    roots: HashSet<&'e str>,
}

fn is_type_kind(kind: &str) -> bool {
    matches!(kind, "class" | "interface" | "enum" | "type")
}

fn is_member_separator(text: &str) -> bool {
    matches!(text, "." | "::")
}

/// Whether the token before `index` makes it the member of something else.
fn is_accessed(tokens: &[Token], index: usize) -> bool {
    let before = index.checked_sub(1).and_then(|before| tokens.get(before));
    before.is_some_and(|token| matches!(token.text, "." | "?." | "::"))
}

fn last_segment(dotted: &str) -> &str {
    dotted.rsplit_once('.').map_or(dotted, |(_, last)| last)
}

fn parent_of(dotted: &str) -> &str {
    dotted.rsplit_once('.').map_or("", |(parent, _)| parent)
}

/// The place in the module that asks, else the first.
fn preferred<'e>(places: &[Place<'e>], module: &str) -> Option<Place<'e>> {
    let own = places.iter().find(|place| place.module == module);
    own.or(places.first()).copied()
}

/// The places that code of `module` means: those of its own module before those of another, a type before anything else.
fn visible<'e>(places: impl Iterator<Item = Place<'e>>, module: &str) -> Vec<Place<'e>> {
    let mut places: Vec<Place> = places.collect();
    let Some(reached) = preferred(&places, module).map(|place| place.module) else {
        return places;
    };
    places.retain(|place| place.module == reached);
    match places.iter().find(|place| place.is_type) {
        Some(place) => vec![*place],
        None => places,
    }
}

/// The class that holds the top-level functions and properties of a Kotlin file.
fn facade_name(entry: &Entry) -> String {
    let tokens = &entry.parsed.tokens;
    let is_named_at = |at: usize| {
        let texts = tokens[at..].iter().map(|token| token.text);
        tokens.len() - at >= JVM_NAME.len() && texts.zip(JVM_NAME).all(|(text, wanted)| text == wanted)
    };
    let named = (0..entry.parsed.header_end)
        .find(|at| is_named_at(*at))
        .and_then(|at| tokens.get(at + JVM_NAME.len()))
        .filter(|token| token.kind == Kind::String);
    if let Some(token) = named {
        let mut characters = token.text.chars();
        characters.next();
        characters.next_back();
        return characters.as_str().to_string();
    }
    let name = entry.file.rsplit('/').next().unwrap_or_default();
    let stem = name.strip_suffix(".kt").filter(|stem| !stem.is_empty()).unwrap_or(name);
    let mut characters = stem.chars();
    let first = characters.next().map(char::to_uppercase);
    let first: String = first.into_iter().flatten().collect();
    format!("{first}{}Kt", characters.as_str())
}

impl<'e> Index<'e> {
    pub fn of(entries: &'e [Entry<'e>]) -> Index<'e> {
        let mut index = Index::default();
        for entry in entries {
            index.add_file(entry);
        }
        index
    }

    fn add_file(&mut self, entry: &'e Entry<'e>) {
        let Entry { file, module, parsed } = entry;
        let package = parsed.package_name.as_str();
        self.packages.entry(package).or_default();
        self.roots.extend(package.split('.').next());
        let mut has_top_level = false;
        for definition in &parsed.definitions {
            if let Some(owner) = &definition.owner {
                self.members.entry((file, owner)).or_default().insert(definition.name);
                continue;
            }
            let is_type = is_type_kind(definition.kind);
            has_top_level |= !is_type;
            self.declare(package, definition.name.into(), Place { file, module, is_type });
        }
        if parsed.kotlin && has_top_level {
            let place = Place {
                file,
                module,
                is_type: true,
            };
            self.declare(package, facade_name(entry).into(), place);
        }
    }

    fn declare(&mut self, package: &'e str, name: Cow<'e, str>, place: Place<'e>) {
        if place.is_type {
            let qualified = if package.is_empty() {
                name.to_string()
            } else {
                format!("{package}.{name}")
            };
            self.types.entry(qualified).or_default().push(place);
        }
        let places = self.packages.entry(package).or_default().entry(name).or_default();
        if places.iter().all(|known| known.file != place.file) {
            places.push(place);
        }
    }

    /// The file of a type by its qualified name.
    fn type_file(&self, qualified: &str, module: &str) -> Option<&'e str> {
        preferred(self.types.get(qualified)?, module).map(|place| place.file)
    }

    fn has_member(&self, file: &str, owner: &str, name: &str) -> bool {
        (self.members.get(&(file, owner))).is_some_and(|names| names.contains(name))
    }

    fn declared(&self, package: &str, name: &str) -> &[Place<'e>] {
        let places = self.packages.get(package).and_then(|names| names.get(name));
        places.map_or(&[], Vec::as_slice)
    }

    /// The files that declare a function, property or constant of a package outside a type.
    fn top_level(&self, package: &str, name: &str, module: &str) -> Vec<Place<'e>> {
        let places = self.declared(package, name).iter().copied();
        visible(places.filter(|place| !place.is_type), module)
    }

    /// The type an import of a member reads from, whose companion Kotlin may name.
    fn member_owner<'n>(&self, parent: &'n str) -> Option<&'n str> {
        let outer = parent_of(parent);
        if self.types.contains_key(parent) {
            Some(parent)
        } else {
            (last_segment(parent) == COMPANION && self.types.contains_key(outer)).then_some(outer)
        }
    }
}
