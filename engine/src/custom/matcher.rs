//! Matchers as a rule file writes them, read and checked once per run. A map with several keys matches a node
//! that every one of them matches.
pub mod metavariables;
mod reader;
mod related;

pub use reader::Reader;

#[derive(Debug)]
pub enum Matcher {
    Kind(String),
    Regex(regex::Regex),
    Pattern(String),
    XPath(String),
    Relation(Relation, Box<Related>),
    All(Vec<Matcher>),
    Any(Vec<Matcher>),
    Not(Box<Matcher>),
    Ref(String),
    /// The node is a name, a member or a call of one that resolves to an import of `module`; `name` is the
    /// exported name, `default`, or `*` for the module namespace, and any name when left out.
    Imports {
        module: String,
        name: Option<String>,
    },
    /// The node's static type: that class exactly, or that class or one that extends or implements it. Java names
    /// are fully qualified; TypeScript names are the type's own name, through the compiler in the typed pass.
    Type {
        name: String,
        exact: bool,
    },
    /// A declaration annotated with that annotation type, by its resolved name.
    Annotated(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Inside,
    Has,
    Precedes,
    Follows,
}

#[derive(Debug)]
pub struct Related {
    /// What the related node matches; none when `field` alone says which child is meant.
    pub matcher: Option<Matcher>,
    pub stop: Stop,
    /// For `has`, the field of the node its child sits in: only that direct child is looked at. For `inside`, the
    /// field of the ancestor the node is in.
    pub field: Option<String>,
}

#[derive(Debug)]
pub enum Stop {
    Neighbor,
    End,
    At(Box<Matcher>),
}

pub const KEYS: &str = "kind, regex, pattern, inside, has, precedes, follows, all, any, not, ref, imports, type, subtypeOf, annotated or xpath";

pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
