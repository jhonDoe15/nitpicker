//! What the declared types of a unit say about its names.
use crate::conditions::node::{Text, Tree, each};
use crate::conditions::unit::Imports;
use rustc_hash::FxHashMap;
use std::collections::HashSet;

pub type Types = FxHashMap<Text, Text>;

const STRINGS: [&str; 4] = ["String", "CharSequence", "StringBuilder", "StringBuffer"];
const LISTS: [&str; 7] = [
    "List",
    "ArrayList",
    "LinkedList",
    "MutableList",
    "Vector",
    "Stack",
    "CopyOnWriteArrayList",
];
const COLLECTIONS: [&str; 22] = [
    "Collection",
    "Set",
    "HashSet",
    "LinkedHashSet",
    "TreeSet",
    "SortedSet",
    "NavigableSet",
    "MutableSet",
    "MutableCollection",
    "Map",
    "HashMap",
    "LinkedHashMap",
    "TreeMap",
    "SortedMap",
    "NavigableMap",
    "MutableMap",
    "ConcurrentHashMap",
    "Deque",
    "ArrayDeque",
    "Queue",
    "PriorityQueue",
    "EnumMap",
];
const ARRAYS: [&str; 9] = [
    "Array",
    "IntArray",
    "LongArray",
    "ShortArray",
    "ByteArray",
    "CharArray",
    "FloatArray",
    "DoubleArray",
    "BooleanArray",
];
const OPTIONALS: [&str; 4] = ["Optional", "OptionalInt", "OptionalLong", "OptionalDouble"];
const FLOATS: [&str; 4] = ["double", "float", "Double", "Float"];
const LIBRARY_PACKAGES: [&str; 3] = ["java.util", "java.util.concurrent", "kotlin.collections"];
const KOTLIN_COLLECTIONS: [&str; 14] = [
    "List",
    "MutableList",
    "Set",
    "MutableSet",
    "Map",
    "MutableMap",
    "Collection",
    "MutableCollection",
    "ArrayList",
    "HashMap",
    "HashSet",
    "LinkedHashMap",
    "LinkedHashSet",
    "ArrayDeque",
];

/// What a type is to the models of its methods.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    String,
    List,
    Collection,
    Array,
    Optional,
    Float,
    Other,
}

impl Kind {
    pub fn is_collection(self) -> bool {
        matches!(self, Kind::List | Kind::Collection)
    }

    pub fn is_searchable(self) -> bool {
        self == Kind::String || self.is_collection()
    }
}

/// The imports of a file and the classes of the project, which tell whether `List` is the library's.
pub struct Resolver<'u> {
    pub imports: &'u Imports,
    pub classes: &'u HashSet<String>,
    pub kotlin: bool,
}

/// The type without its arguments: up to the first `<` that no line break follows.
pub fn without_generics(text: &str) -> &str {
    let is_break = |character| matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}');
    let last_line = text.rfind(is_break).map_or(0, |at| at + 1);
    match text[last_line..].find('<') {
        Some(at) => &text[..last_line + at],
        None => text,
    }
}

pub fn without_mark(text: &str) -> &str {
    text.strip_suffix('?').unwrap_or(text)
}

/// The name of a type without its package, arguments and question mark.
pub fn base_name(text: &str) -> &str {
    let bare = without_mark(without_generics(text)).trim();
    bare.rsplit('.').next().unwrap_or(bare)
}

fn package_of(import: &str) -> &str {
    match import.rfind('.') {
        Some(at) => &import[..at],
        None => import.char_indices().last().map_or("", |(at, _)| &import[..at]),
    }
}

impl Resolver<'_> {
    fn is_library(&self, name: &str, text: &str) -> bool {
        let named = without_generics(text);
        let imported = |import: &String| {
            import.strip_suffix(name).is_some_and(|head| head.ends_with('.'))
                && LIBRARY_PACKAGES.contains(&package_of(import))
        };
        let claimed = || self.classes.contains(name) || self.imports.classes.iter().any(|class| class == name);
        let starred = || {
            let mut stars = self.imports.stars.iter();
            stars.any(|star| LIBRARY_PACKAGES.contains(&star.as_str()))
        };
        named.starts_with("java.util.")
            || named.starts_with("kotlin.collections.")
            || self.imports.names.iter().any(imported)
            || (!claimed() && (starred() || (self.kotlin && KOTLIN_COLLECTIONS.contains(&name))))
    }
}

fn kind_named(name: &str) -> Kind {
    let kinds: [(Kind, &[&str]); 6] = [
        (Kind::String, &STRINGS),
        (Kind::List, &LISTS),
        (Kind::Collection, &COLLECTIONS),
        (Kind::Array, &ARRAYS),
        (Kind::Optional, &OPTIONALS),
        (Kind::Float, &FLOATS),
    ];
    kinds
        .iter()
        .find(|(_, names)| names.contains(&name))
        .map_or(Kind::Other, |(kind, _)| *kind)
}

pub fn kind_of(text: &str, resolver: Option<&Resolver>) -> Kind {
    if text.ends_with("[]") {
        return Kind::Array;
    }
    let name = base_name(text);
    let kind = kind_named(name);
    let is_library = matches!(kind, Kind::List | Kind::Collection | Kind::Optional);
    if is_library && resolver.is_some_and(|resolver| !resolver.is_library(name, text)) {
        return Kind::Other;
    }
    kind
}

/// The nodes that give a name: parameters, declarations and loops over values.
pub fn declares(node: &Tree) -> bool {
    matches!(node.kind, "parameter" | "declare" | "foreach")
}

/// The type of every name that is declared with one type only.
pub fn declared_types(tree: &Tree) -> Types {
    let mut types = Types::default();
    each(tree, &mut |node| {
        let Some(target) = node
            .children
            .get(1)
            .filter(|target| declares(node) && target.is("name"))
        else {
            return;
        };
        let name = target
            .value
            .clone()
            .expect("condition tree: a declared name has a value");
        let of = node.first();
        let text = of.value.clone().filter(|_| of.is("type")).unwrap_or_else(|| "".into());
        types
            .entry(name)
            .and_modify(|known| {
                if *known != text {
                    *known = "".into();
                }
            })
            .or_insert(text);
    });
    types.retain(|_, text| !text.is_empty());
    types
}
