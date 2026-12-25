//! What one scope (a file, an inline module or a block) brings into being: the items it defines, the names its
//! `use` and `extern crate` declarations bind, with the path each stands for as written, and its glob imports.
//! Use trees are read from their text, so groups, `self`, aliases, `_` and leading `::` take one small parser.
mod tables;

use crate::engine::source::{SourceFile, named_children};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

/// The first segment of a path that names a crate outright: a leading `::`, or the crate of an `extern crate`.
pub const EXTERN: &str = "::";
const SELF: &str = "self";
const GLOB: &str = "*";
const LIST_OPEN: &str = "{";
const LIST_CLOSE: &str = "}";
const SEPARATOR: &str = ",";

/// Items that bind a name in the scope they are written in.
const ITEMS: &[&str] = &[
    "struct_item",
    "enum_item",
    "union_item",
    "trait_item",
    "type_item",
    "function_item",
    "const_item",
    "static_item",
    "macro_definition",
    "mod_item",
];

/// Items that take a name only where a value is read: a path's first segment never names one.
const VALUES: &[&str] = &["function_item", "const_item", "static_item"];

#[derive(Default)]
pub struct Scope {
    /// The names the scope's own items take: types, functions, constants, macros and modules.
    pub items: HashSet<String>,
    /// Each name a `use` or `extern crate` binds, with the path it stands for, segments as written.
    pub imports: HashMap<String, Vec<String>>,
    /// The paths of `use path::*`.
    pub globs: Vec<Vec<String>>,
    /// Every path a `use` in the scope names, `as _` ones and repeated names included.
    pub used: Vec<Used>,
    /// Whether the scope holds what may declare names that are not read: a macro call or a foreign block.
    pub open: bool,
    /// The modules the scope's `table!` calls declare.
    pub tables: HashSet<String>,
}

pub struct Used {
    pub path: Vec<String>,
    pub glob: bool,
}

/// The scope whose items `holder` holds: a `source_file`, the `declaration_list` of an inline module, or a block.
pub fn of(file: &SourceFile, holder: Node) -> Scope {
    let mut scope = Scope::default();
    for item in named_children(holder) {
        match item.kind() {
            "use_declaration" => uses(&tokens(file.text_of(item)), &mut scope),
            "extern_crate_declaration" => extern_crate(&tokens(file.text_of(item)), &mut scope),
            "macro_invocation" | "foreign_mod_item" => {
                scope.open = true;
                scope.tables.extend(tables::declared(file.text_of(item)));
            }
            "expression_statement"
                if item
                    .named_child(0)
                    .is_some_and(|inner| inner.kind() == "macro_invocation") =>
            {
                scope.open = true;
                scope.tables.extend(tables::declared(file.text_of(item)));
            }
            kind if ITEMS.contains(&kind) => {
                if let Some(name) = item.child_by_field_name("name") {
                    scope.items.insert(plain(file.text_of(name)));
                }
            }
            _ => {}
        }
    }
    scope
}

/// The scope of a block given as its items, each with its kind, its text and its name: a block in the arguments of a
/// macro has no node that `of` could read. `rooted` leaves out what cannot be the first segment of a longer path.
pub(in crate::rust) fn of_items<'t>(
    items: impl Iterator<Item = (&'t str, &'t str, Option<&'t str>)>,
    rooted: bool,
) -> Scope {
    let mut scope = Scope::default();
    for (kind, text, name) in items {
        if kind == "use_declaration" {
            uses(&tokens(text), &mut scope);
        } else if ITEMS.contains(&kind) && !(rooted && VALUES.contains(&kind)) {
            scope.items.extend(name.map(plain));
        }
    }
    scope
}

/// The paths one `use` declaration names.
pub fn used(text: &str) -> Vec<Used> {
    let mut scope = Scope::default();
    uses(&tokens(text), &mut scope);
    scope.used
}

/// A name without the `r#` of a raw identifier.
pub fn plain(name: &str) -> String {
    name.strip_prefix("r#").unwrap_or(name).to_string()
}

fn word(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_' || first == '$')
}

/// The tokens of a declaration: words (raw identifiers without `r#`), `::` and single marks; comments dropped.
pub fn tokens(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let next = letters.peek().copied();
        match (letter, next) {
            (_, _) if letter.is_whitespace() => {}
            ('/', Some('/')) => {
                letters.by_ref().find(|inner| *inner == '\n');
            }
            ('/', Some('*')) => {
                letters.next();
                let mut last = ' ';
                letters
                    .by_ref()
                    .find(|inner| std::mem::replace(&mut last, *inner) == '*' && *inner == '/');
            }
            (':', Some(':')) => {
                letters.next();
                found.push(EXTERN.to_string());
            }
            _ if letter.is_alphanumeric() || matches!(letter, '_' | '$' | '#') => {
                let mut name = letter.to_string();
                while let Some(inner) =
                    letters.next_if(|inner| inner.is_alphanumeric() || matches!(inner, '_' | '$' | '#'))
                {
                    name.push(inner);
                }
                found.push(plain(&name));
            }
            _ => found.push(letter.to_string()),
        }
    }
    found
}

/// The names a `use` declaration binds: the tree after the `use` keyword (a visibility before it is skipped).
fn uses(tokens: &[String], scope: &mut Scope) {
    let Some(keyword) = tokens.iter().position(|token| token == "use") else {
        return;
    };
    let mut reader = Reader {
        tokens,
        at: keyword + 1,
    };
    reader.tree(&[], scope);
}

/// `extern crate name;` binds `name`, `extern crate name as alias;` binds `alias`, to the crate; `extern crate
/// self as alias;` to the crate being compiled.
fn extern_crate(tokens: &[String], scope: &mut Scope) {
    let Some(keyword) = tokens.iter().position(|token| token == "crate") else {
        return;
    };
    let Some(name) = tokens.get(keyword + 1).filter(|name| word(name)) else {
        return;
    };
    let alias = match tokens.get(keyword + 2).map(String::as_str) {
        Some("as") => tokens.get(keyword + 3).filter(|alias| word(alias)).unwrap_or(name),
        _ => name,
    };
    let path = if name == SELF {
        vec!["crate".to_string()]
    } else {
        vec![EXTERN.to_string(), name.clone()]
    };
    scope.imports.insert(alias.clone(), path);
}

struct Reader<'t> {
    tokens: &'t [String],
    at: usize,
}

impl<'t> Reader<'t> {
    fn peek(&self) -> Option<&'t str> {
        self.tokens.get(self.at).map(String::as_str)
    }

    /// One use tree under `prefix`: a path, then a glob, a `{..}` group, or the end with an optional `as` alias.
    fn tree(&mut self, prefix: &[String], scope: &mut Scope) {
        let mut path = prefix.to_vec();
        if path.is_empty() && self.peek() == Some(EXTERN) {
            path.push(EXTERN.to_string());
            self.at += 1;
        }
        loop {
            match self.peek() {
                Some(LIST_OPEN) => {
                    self.at += 1;
                    self.list(&path, scope);
                    return;
                }
                Some(GLOB) => {
                    self.at += 1;
                    scope.used.push(Used {
                        path: path.clone(),
                        glob: true,
                    });
                    scope.globs.push(path);
                    return;
                }
                Some(segment) if word(segment) => {
                    path.push(segment.to_string());
                    self.at += 1;
                    if self.peek() != Some(EXTERN) {
                        break;
                    }
                    self.at += 1;
                }
                _ => return,
            }
        }
        self.bind(path, scope);
    }

    /// Binds the last segment of a finished path, or its alias; `a::{self}` binds `a`, and `as _` binds nothing.
    fn bind(&mut self, mut path: Vec<String>, scope: &mut Scope) {
        if path.last().is_some_and(|last| last == SELF) {
            path.pop();
        }
        scope.used.push(Used {
            path: path.clone(),
            glob: false,
        });
        let mut name = path.last().cloned().unwrap_or_default();
        if self.peek() == Some("as") {
            self.at += 1;
            name = self.peek().filter(|alias| word(alias)).unwrap_or_default().to_string();
            self.at += 1;
        }
        if word(&name) && name != "_" && path.last() != Some(&EXTERN.to_string()) {
            scope.imports.insert(name, path);
        }
    }

    /// The trees of a `{..}` group, up to its closing brace.
    fn list(&mut self, prefix: &[String], scope: &mut Scope) {
        while let Some(token) = self.peek() {
            match token {
                LIST_CLOSE => {
                    self.at += 1;
                    return;
                }
                SEPARATOR => self.at += 1,
                _ => {
                    let before = self.at;
                    self.tree(prefix, scope);
                    self.at = self.at.max(before + 1);
                }
            }
        }
    }
}

/// The implicit prelude every module sees, by edition: the names a rule is likely to ask about, with the path the
/// standard library defines them at.
const PRELUDE: &[(&str, &str)] = &[
    ("Option", "std::option::Option"),
    ("Some", "std::option::Option::Some"),
    ("None", "std::option::Option::None"),
    ("Result", "std::result::Result"),
    ("Ok", "std::result::Result::Ok"),
    ("Err", "std::result::Result::Err"),
    ("Vec", "std::vec::Vec"),
    ("String", "std::string::String"),
    ("ToString", "std::string::ToString"),
    ("Box", "std::boxed::Box"),
    ("ToOwned", "std::borrow::ToOwned"),
    ("Clone", "std::clone::Clone"),
    ("Copy", "std::marker::Copy"),
    ("Send", "std::marker::Send"),
    ("Sync", "std::marker::Sync"),
    ("Sized", "std::marker::Sized"),
    ("Unpin", "std::marker::Unpin"),
    ("Default", "std::default::Default"),
    ("Drop", "std::ops::Drop"),
    ("Fn", "std::ops::Fn"),
    ("FnMut", "std::ops::FnMut"),
    ("FnOnce", "std::ops::FnOnce"),
    ("drop", "std::mem::drop"),
    ("Iterator", "std::iter::Iterator"),
    ("IntoIterator", "std::iter::IntoIterator"),
    ("Extend", "std::iter::Extend"),
    ("DoubleEndedIterator", "std::iter::DoubleEndedIterator"),
    ("ExactSizeIterator", "std::iter::ExactSizeIterator"),
    ("AsRef", "std::convert::AsRef"),
    ("AsMut", "std::convert::AsMut"),
    ("Into", "std::convert::Into"),
    ("From", "std::convert::From"),
    ("PartialEq", "std::cmp::PartialEq"),
    ("Eq", "std::cmp::Eq"),
    ("PartialOrd", "std::cmp::PartialOrd"),
    ("Ord", "std::cmp::Ord"),
];
const PRELUDE_2021: &[(&str, &str)] = &[
    ("TryFrom", "std::convert::TryFrom"),
    ("TryInto", "std::convert::TryInto"),
    ("FromIterator", "std::iter::FromIterator"),
];
const PRELUDE_2024: &[(&str, &str)] = &[
    ("Future", "std::future::Future"),
    ("IntoFuture", "std::future::IntoFuture"),
];

/// Where the implicit prelude of an edition puts a name.
pub fn prelude(name: &str, edition: u16) -> Option<&'static str> {
    let editions: [(u16, &[(&str, &str)]); 3] = [(2015, PRELUDE), (2021, PRELUDE_2021), (2024, PRELUDE_2024)];
    let tables = editions.into_iter().filter(|(since, _)| edition >= *since);
    tables
        .flat_map(|(_, table)| table.iter())
        .find(|(written, _)| *written == name)
        .map(|(_, path)| *path)
}

/// The members of the preludes crates offer for `use krate::prelude::*`, with the paths they re-export (the
/// extension traits they bring in as `_` take no name): the only globs from outside the workspace whose names are
/// known.
const KNOWN_GLOBS: &[(&str, &[(&str, &str)])] = &[
    (
        "std::io::prelude",
        &[
            ("Read", "std::io::Read"),
            ("Write", "std::io::Write"),
            ("BufRead", "std::io::BufRead"),
            ("Seek", "std::io::Seek"),
        ],
    ),
    (
        "futures::prelude",
        &[
            ("future", "futures::future"),
            ("Future", "futures::future::Future"),
            ("TryFuture", "futures::future::TryFuture"),
            ("stream", "futures::stream"),
            ("Stream", "futures::stream::Stream"),
            ("TryStream", "futures::stream::TryStream"),
            ("sink", "futures::sink"),
            ("Sink", "futures::sink::Sink"),
            ("AsyncBufRead", "futures::io::AsyncBufRead"),
            ("AsyncRead", "futures::io::AsyncRead"),
            ("AsyncSeek", "futures::io::AsyncSeek"),
            ("AsyncWrite", "futures::io::AsyncWrite"),
        ],
    ),
    (
        "tokio::prelude",
        &[
            ("io", "tokio::io"),
            ("AsyncBufRead", "tokio::io::AsyncBufRead"),
            ("AsyncRead", "tokio::io::AsyncRead"),
            ("AsyncWrite", "tokio::io::AsyncWrite"),
        ],
    ),
];

/// The members of a well-known prelude, by the canonical path of the glob's module.
pub fn known_glob(module: &str) -> Option<&'static [(&'static str, &'static str)]> {
    KNOWN_GLOBS
        .iter()
        .find(|(path, _)| *path == module)
        .map(|(_, members)| *members)
}
