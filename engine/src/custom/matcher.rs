//! Matchers as a rule file writes them, read and checked once per run. A map with several keys matches a node
//! that every one of them matches.
use super::language::Language;
use super::tree::{At, Item, Value};

#[derive(Debug)]
pub enum Matcher {
    Kind(String),
    Regex(regex::Regex),
    Pattern(Pattern),
    XPath(String),
    Relation(Relation, Box<Related>),
    All(Vec<Matcher>),
    Any(Vec<Matcher>),
    Not(Box<Matcher>),
    Ref(String),
}

#[derive(Debug)]
pub struct Pattern {
    pub source: String,
    /// The kind of the node the pattern stands for, when the language tells it.
    pub kind: Option<String>,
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

pub const KEYS: &str = "kind, regex, pattern, inside, has, precedes, follows, all, any, not, ref or xpath";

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
    entries.iter().find(|(key, _, _)| key == "kind").and_then(|(_, _, item)| item.text())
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
            return self.problem(item.at, format!("a matcher is a map with {KEYS}; this is {}", item.describe()));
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
        Some(if parts.len() == 1 { parts.remove(0) } else { Matcher::All(parts) })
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
                    Ok(kind) => Some(Matcher::Pattern(Pattern { source: source.to_string(), kind })),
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
                Some(relation) => self.related(relation, item, self.owner(siblings).as_deref()).map(|related| Matcher::Relation(relation, Box::new(related))),
                None => self.problem(at, format!("unknown matcher key `{key}`; use {KEYS}")),
            },
        }
    }

    /// The kind a matcher map names, by `kind` or by the root of its `pattern`.
    fn owner(&self, entries: &[(String, At, Item)]) -> Option<String> {
        let pattern = entries.iter().find(|(key, _, _)| key == "pattern").and_then(|(_, _, item)| item.text());
        kind_of(entries).map(str::to_string).or_else(|| pattern.and_then(|source| self.language.pattern(source).ok().flatten()))
    }

    fn related(&mut self, relation: Relation, item: &Item, outer: Option<&str>) -> Option<Related> {
        let Value::Map(entries) = &item.value else {
            return self.problem(item.at, format!("a matcher is a map with {KEYS}; this is {}", item.describe()));
        };
        let stop = match entries.iter().find(|(key, _, _)| key == "stopBy") {
            None => Some(Stop::End),
            Some((_, _, value)) => match value.text() {
                Some("neighbor") => Some(Stop::Neighbor),
                Some("end") => Some(Stop::End),
                Some(other) => self.problem(value.at, format!("`stopBy` is neighbor, end or a matcher, not `{other}`")),
                None => self.matcher(value).map(|matcher| Stop::At(Box::new(matcher))),
            },
        };
        let field = entries.iter().find(|(key, _, _)| key == "field").and_then(|(_, place, value)| self.field(relation, *place, value, entries, outer));
        let fielded = entries.iter().any(|(key, _, _)| key == "field");
        let alone = fielded && entries.iter().all(|(key, _, _)| key == "field" || key == "stopBy");
        let matcher = if alone { None } else { Some(self.entries(item.at, entries, &["stopBy", "field"])) };
        match (matcher, stop) {
            (Some(None), _) | (_, None) => None,
            _ if fielded && field.is_none() => None,
            (matcher, Some(stop)) => Some(Related { matcher: matcher.flatten(), stop, field }),
        }
    }

    fn field(&mut self, relation: Relation, at: At, item: &Item, entries: &[(String, At, Item)], outer: Option<&str>) -> Option<String> {
        let name = self.text("field", item)?;
        if !self.language.has_fields() {
            return self.problem(at, format!("{} trees have no named fields; match the child with `has` and `kind`", self.language.tree()));
        }
        if !matches!(relation, Relation::Has | Relation::Inside) {
            return self.problem(at, "`field` belongs inside `has` or `inside`".into());
        }
        let owner = if relation == Relation::Has { outer.map(str::to_string) } else { self.owner(entries) };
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

pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Metavariables: `$NAME` stands for one node, `$$$NAME` for any number of them, `$_` and `$$$_` for nodes that
/// are not kept.
pub mod metavariables {
    use std::sync::LazyLock;

    static NAMED: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"\$(?:\$\$)?([A-Z_][A-Z0-9_]*)").expect("regex"));

    pub fn pattern() -> &'static regex::Regex {
        &NAMED
    }

    /// The names a snippet captures, without the `$` signs, in order of first use.
    pub fn captured(snippet: &str) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for found in NAMED.captures_iter(snippet) {
            let name = &found[1];
            if name != "_" && !names.iter().any(|seen| seen == name) {
                names.push(name.to_string());
            }
        }
        names
    }

    /// The metavariables a text uses, with the byte offset of each.
    pub fn used(text: &str) -> Vec<(usize, String)> {
        NAMED.captures_iter(text).filter(|found| &found[1] != "_").map(|found| (found.get(0).map_or(0, |all| all.start()), found[1].to_string())).collect()
    }

    /// The name in a `where` key or a `report` value, written `$NAME`.
    pub fn name(written: &str) -> Option<&str> {
        let name = written.strip_prefix("$$$").or_else(|| written.strip_prefix('$'))?;
        let valid = name.starts_with(|first: char| first.is_ascii_uppercase() || first == '_')
            && name.chars().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_');
        (valid && name != "_").then_some(name)
    }
}
