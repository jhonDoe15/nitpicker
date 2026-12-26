//! Matchers as a rule file writes them, read and checked once per run. A map with several keys matches a node
//! that every one of them matches.
use super::language::Language;
use super::tree::{At, Item, Value};

pub mod metavariables;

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

/// Reads matchers for one rule, keeping every problem it meets.
pub struct Reader<'r> {
    pub language: Language,
    pub defined: &'r [String],
    pub problems: Vec<(At, String)>,
}

fn relation(key: &str) -> Option<Relation> {
    match key {
        "inside" => Some(Relation::Inside),
        "has" => Some(Relation::Has),
        "precedes" => Some(Relation::Precedes),
        "follows" => Some(Relation::Follows),
        _ => None,
    }
}

fn kind_of(entries: &[(String, At, Item)]) -> Option<&str> {
    entries
        .iter()
        .find(|(key, _, _)| key == "kind")
        .and_then(|(_, _, item)| item.text())
}

impl Reader<'_> {
    fn problem<T>(&mut self, at: At, message: String) -> Option<T> {
        self.problems.push((at, message));
        None
    }

    fn text<'i>(&mut self, key: &str, item: &'i Item) -> Option<&'i str> {
        match item.text() {
            Some(text) => Some(text),
            None => self.problem(item.at, format!("`{key}` must be a text, not {}", item.describe())),
        }
    }

    pub fn matcher(&mut self, item: &Item) -> Option<Matcher> {
        let Value::Map(entries) = &item.value else {
            return self.problem(
                item.at,
                format!("a matcher is a map with {KEYS}; this is {}", item.describe()),
            );
        };
        self.entries(item.at, entries, &[])
    }

    fn entries(&mut self, at: At, entries: &[(String, At, Item)], extra: &[&str]) -> Option<Matcher> {
        let mut parts = Vec::new();
        let mut broken = false;
        for (key, place, value) in entries.iter().filter(|(key, _, _)| !extra.contains(&key.as_str())) {
            match self.one(key, *place, value, entries) {
                Some(part) => parts.push(part),
                None => broken = true,
            }
        }
        if parts.is_empty() && !broken {
            return self.problem(at, format!("a matcher needs at least one of {KEYS}"));
        }
        if broken {
            return None;
        }
        Some(if parts.len() == 1 {
            parts.remove(0)
        } else {
            Matcher::All(parts)
        })
    }

    fn one(&mut self, key: &str, at: At, item: &Item, siblings: &[(String, At, Item)]) -> Option<Matcher> {
        match key {
            "kind" => {
                let kind = self.text(key, item)?;
                if self.language.knows_kind(kind) {
                    return Some(Matcher::Kind(kind.to_string()));
                }
                let near = self.language.near(kind);
                let hint = if near.is_empty() { String::new() } else { format!(" (did you mean {}?)", near.join(", ")) };
                self.problem(item.at, format!("`{kind}` is no {} node kind{hint}", self.language.tree()))
            }
            "regex" => {
                let source = self.text(key, item)?;
                match regex::Regex::new(source) {
                    Ok(compiled) => Some(Matcher::Regex(compiled)),
                    Err(error) => self.problem(item.at, format!("the regular expression does not compile: {}", one_line(&error.to_string()))),
                }
            }
            "pattern" => {
                let source = self.text(key, item)?;
                match self.language.pattern(source) {
                    Ok(_) => Some(Matcher::Pattern(source.to_string())),
                    Err(reason) => self.problem(item.at, format!("the pattern does not parse as {}: {}", self.language.name(), one_line(&reason))),
                }
            }
            "xpath" if self.language == Language::Java => {
                let query = self.text(key, item)?;
                match self.language.xpath(query) {
                    Ok(()) => Some(Matcher::XPath(query.to_string())),
                    Err(reason) => self.problem(item.at, format!("in the XPath query: {}", one_line(&reason))),
                }
            }
            "xpath" => self.problem(at, "`xpath` is for java rules only".into()),
            "imports" if matches!(self.language, Language::TypeScript | Language::JavaScript) => self.imports(item),
            "imports" if self.language == Language::Rust => self.problem(at, "`imports` is for typescript and javascript rules; a rust rule matches the `use_declaration` with `pattern`".into()),
            "imports" => self.problem(at, "`imports` is for typescript and javascript rules; a java rule matches the class with `type`".into()),
            "type" | "subtypeOf" | "annotated" if self.language == Language::Java => {
                let name = self.text(key, item)?;
                if !qualified(name) {
                    return self.problem(item.at, format!("`{key}` is a fully qualified name like `java.util.Date`, not `{name}`"));
                }
                Some(match key {
                    "annotated" => Matcher::Annotated(name.replace('$', ".")),
                    _ => Matcher::Type { name: name.replace('$', "."), exact: key == "type" },
                })
            }
            "type" | "subtypeOf" if self.language == Language::TypeScript => {
                let name = self.text(key, item)?;
                if !plain(name) {
                    return self.problem(item.at, format!("`{key}` of a typescript rule is a type's name like `Promise`, not `{name}`"));
                }
                Some(Matcher::Type { name: name.to_string(), exact: key == "type" })
            }
            "type" | "subtypeOf" if self.language == Language::Rust => self.problem(at, format!("`{key}` is for typescript and java rules: custom rust rules run without types")),
            "type" | "subtypeOf" => self.problem(at, format!("`{key}` is for typescript and java rules: javascript rules run without the compiler's types")),
            "annotated" => self.problem(at, "`annotated` is for java rules only".into()),
            "ref" => {
                let name = self.text(key, item)?;
                if self.defined.iter().any(|defined| defined == name) {
                    return Some(Matcher::Ref(name.to_string()));
                }
                self.problem(item.at, format!("`ref: {name}` names no matcher under `define`"))
            }
            "all" | "any" => {
                let Value::List(items) = &item.value else {
                    return self.problem(item.at, format!("`{key}` must be a list of matchers, not {}", item.describe()));
                };
                if items.is_empty() {
                    return self.problem(item.at, format!("`{key}` needs at least one matcher"));
                }
                let read: Vec<_> = items.iter().map(|item| self.matcher(item)).collect();
                let read: Option<Vec<_>> = read.into_iter().collect();
                read.map(|list| if key == "all" { Matcher::All(list) } else { Matcher::Any(list) })
            }
            "not" => self.matcher(item).map(|inner| Matcher::Not(Box::new(inner))),
            "field" | "stopBy" => self.problem(at, format!("`{key}` belongs inside `inside`, `has`, `precedes` or `follows`")),
            _ => match relation(key) {
                Some(relation) => {
                    let related = self.related(relation, item, self.owner(siblings).as_deref())?;
                    Some(Matcher::Relation(relation, Box::new(related)))
                }
                None => self.problem(at, format!("unknown matcher key `{key}`; use {KEYS}")),
            },
        }
    }

    fn filled(&mut self, key: &str, item: &Item) -> Option<String> {
        match self.text(key, item)? {
            text if text.trim().is_empty() => self.problem(item.at, format!("`{key}` is empty")),
            text => Some(text.to_string()),
        }
    }

    fn imports(&mut self, item: &Item) -> Option<Matcher> {
        let Value::Map(entries) = &item.value else {
            return self.problem(
                item.at,
                format!(
                    "`imports` is a map with `module` and an optional `name`, not {}",
                    item.describe()
                ),
            );
        };
        let mut broken = false;
        for (key, at, _) in entries.iter().filter(|(key, _, _)| key != "module" && key != "name") {
            broken = true;
            self.problem::<()>(*at, format!("unknown key `{key}` in `imports`; use module, name"));
        }
        let value = |key: &str| {
            entries
                .iter()
                .find(|(name, _, _)| name == key)
                .map(|(_, _, value)| value)
        };
        let module = match value("module") {
            Some(item) => self.filled("module", item),
            None => self.problem(
                item.at,
                "`imports` needs `module`, the module specifier as the import writes it".into(),
            ),
        };
        let name = match value("name") {
            Some(item) => self.filled("name", item).map(Some),
            None => Some(None),
        };
        match (module, name) {
            (Some(module), Some(name)) if !broken => Some(Matcher::Imports { module, name }),
            _ => None,
        }
    }

    /// The kind a matcher map names, by `kind` or by the root of its `pattern`.
    fn owner(&self, entries: &[(String, At, Item)]) -> Option<String> {
        let pattern = entries
            .iter()
            .find(|(key, _, _)| key == "pattern")
            .and_then(|(_, _, item)| item.text());
        kind_of(entries)
            .map(str::to_string)
            .or_else(|| pattern.and_then(|source| self.language.pattern(source).ok().flatten()))
    }

    fn related(&mut self, relation: Relation, item: &Item, outer: Option<&str>) -> Option<Related> {
        let Value::Map(entries) = &item.value else {
            return self.problem(
                item.at,
                format!("a matcher is a map with {KEYS}; this is {}", item.describe()),
            );
        };
        let stop = match entries.iter().find(|(key, _, _)| key == "stopBy") {
            None => Some(Stop::End),
            Some((_, _, value)) => match value.text() {
                Some("neighbor") => Some(Stop::Neighbor),
                Some("end") => Some(Stop::End),
                Some(other) => self.problem(
                    value.at,
                    format!("`stopBy` is neighbor, end or a matcher, not `{other}`"),
                ),
                None => self.matcher(value).map(|matcher| Stop::At(Box::new(matcher))),
            },
        };
        let field = entries
            .iter()
            .find(|(key, _, _)| key == "field")
            .and_then(|(_, place, value)| self.field(relation, *place, value, entries, outer));
        let fielded = entries.iter().any(|(key, _, _)| key == "field");
        let alone = fielded && entries.iter().all(|(key, _, _)| key == "field" || key == "stopBy");
        let matcher = if alone {
            None
        } else {
            Some(self.entries(item.at, entries, &["stopBy", "field"]))
        };
        match (matcher, stop) {
            (Some(None), _) | (_, None) => None,
            _ if fielded && field.is_none() => None,
            (matcher, Some(stop)) => Some(Related {
                matcher: matcher.flatten(),
                stop,
                field,
            }),
        }
    }

    fn field(
        &mut self,
        relation: Relation,
        at: At,
        item: &Item,
        entries: &[(String, At, Item)],
        outer: Option<&str>,
    ) -> Option<String> {
        let name = self.text("field", item)?;
        if !self.language.has_fields() {
            return self.problem(
                at,
                format!(
                    "{} trees have no named fields; match the child with `has` and `kind`",
                    self.language.tree()
                ),
            );
        }
        if !matches!(relation, Relation::Has | Relation::Inside) {
            return self.problem(at, "`field` belongs inside `has` or `inside`".into());
        }
        let owner = if relation == Relation::Has {
            outer.map(str::to_string)
        } else {
            self.owner(entries)
        };
        let owner = owner.as_deref();
        if self.language.knows_field(owner, name) {
            return Some(name.to_string());
        }
        let message = match owner {
            Some(kind) => format!("`{kind}` has no field `{name}`"),
            None => format!("`{name}` is no field of any {} node", self.language.tree()),
        };
        self.problem(item.at, message)
    }
}

/// A TypeScript type's own name: one identifier, like `Promise` or `string`.
fn plain(name: &str) -> bool {
    name.starts_with(|first: char| first.is_alphabetic() || first == '_' || first == '$')
        && name
            .chars()
            .all(|letter| letter.is_alphanumeric() || letter == '_' || letter == '$')
}

/// A dotted Java name: `java.util.Date`, `java.util.Map$Entry`, or a primitive like `int`.
fn qualified(name: &str) -> bool {
    const PRIMITIVES: &[&str] = &[
        "boolean", "byte", "char", "short", "int", "long", "float", "double", "void",
    ];

    let part = |part: &str| {
        part.starts_with(|first: char| first.is_alphabetic() || first == '_')
            && part
                .chars()
                .all(|letter| letter.is_alphanumeric() || letter == '_' || letter == '$')
    };
    (name.contains('.') || PRIMITIVES.contains(&name)) && name.split('.').all(part)
}

pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
