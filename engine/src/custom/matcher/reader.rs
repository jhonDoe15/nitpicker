//! Reads one matcher map, key by key.
use super::super::language::Language;
use super::super::tree::{At, Item, Value};
use super::related::relation;
use super::{KEYS, Matcher, one_line};

/// Reads matchers for one rule, keeping every problem it meets.
pub struct Reader<'r> {
    pub language: Language,
    pub defined: &'r [String],
    pub problems: Vec<(At, String)>,
}

impl Reader<'_> {
    pub(super) fn problem<T>(&mut self, at: At, message: String) -> Option<T> {
        self.problems.push((at, message));
        None
    }

    pub(super) fn text<'i>(&mut self, key: &str, item: &'i Item) -> Option<&'i str> {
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

    pub(super) fn entries(&mut self, at: At, entries: &[(String, At, Item)], extra: &[&str]) -> Option<Matcher> {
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
        if let Some(reason) = self.out_of_language(key) {
            return self.problem(at, reason);
        }
        match key {
            "kind" => self.kind(item),
            "regex" => {
                let compiled = regex::Regex::new(self.text(key, item)?);
                let compiled = compiled.map_err(|error| error.to_string());
                self.written(item, "the regular expression does not compile", compiled)
                    .map(Matcher::Regex)
            }
            "pattern" => {
                let source = self.text(key, item)?;
                let wrong = format!("the pattern does not parse as {}", self.language.name());
                self.written(item, &wrong, self.language.pattern(source))
                    .map(|_| Matcher::Pattern(source.to_string()))
            }
            "xpath" => {
                let query = self.text(key, item)?;
                self.written(item, "in the XPath query", self.language.xpath(query))
                    .map(|()| Matcher::XPath(query.to_string()))
            }
            "imports" => self.imports(item),
            "type" | "subtypeOf" | "annotated" => self.type_name(key, item),
            "ref" => {
                let name = self.text(key, item)?;
                if self.defined.iter().any(|defined| defined == name) {
                    return Some(Matcher::Ref(name.to_string()));
                }
                self.problem(item.at, format!("`ref: {name}` names no matcher under `define`"))
            }
            "all" => self.list(key, item).map(Matcher::All),
            "any" => self.list(key, item).map(Matcher::Any),
            "not" => self.matcher(item).map(|inner| Matcher::Not(Box::new(inner))),
            "field" | "stopBy" => self.problem(
                at,
                format!("`{key}` belongs inside `inside`, `has`, `precedes` or `follows`"),
            ),
            _ => match relation(key) {
                Some(relation) => {
                    let related = self.related(relation, item, self.owner(siblings).as_deref())?;
                    Some(Matcher::Relation(relation, Box::new(related)))
                }
                None => self.problem(at, format!("unknown matcher key `{key}`; use {KEYS}")),
            },
        }
    }

    /// Why rules of this language cannot use a key that others can.
    fn out_of_language(&self, key: &str) -> Option<String> {
        let language = self.language;
        match key {
            "xpath" | "annotated" if language != Language::Java => Some(format!("`{key}` is for java rules only")),
            "imports" if !language.is_script() => {
                let instead = match language {
                    Language::Rust => "a rust rule matches the `use_declaration` with `pattern`",
                    Language::Python => "a python rule matches `StmtImport` or `StmtImportFrom`",
                    _ => "a java rule matches the class with `type`",
                };
                Some(format!("`imports` is for typescript and javascript rules; {instead}"))
            }
            "type" | "subtypeOf" if !matches!(language, Language::Java | Language::TypeScript) => {
                let missing = match language {
                    Language::Rust => "custom rust rules run without types",
                    Language::Python => "custom python rules run without types",
                    _ => "javascript rules run without the compiler's types",
                };
                Some(format!("`{key}` is for typescript and java rules: {missing}"))
            }
            _ => None,
        }
    }

    /// What a text was read as, or the reason why it is wrong as a problem.
    fn written<T>(&mut self, item: &Item, wrong: &str, read: Result<T, String>) -> Option<T> {
        match read {
            Ok(read) => Some(read),
            Err(reason) => self.problem(item.at, format!("{wrong}: {}", one_line(&reason))),
        }
    }

    fn kind(&mut self, item: &Item) -> Option<Matcher> {
        let kind = self.text("kind", item)?;
        if self.language.knows_kind(kind) {
            return Some(Matcher::Kind(kind.to_string()));
        }
        let near = self.language.near(kind);
        let hint = if near.is_empty() {
            String::new()
        } else {
            format!(" (did you mean {}?)", near.join(", "))
        };
        self.problem(
            item.at,
            format!("`{kind}` is no {} node kind{hint}", self.language.tree()),
        )
    }

    fn type_name(&mut self, key: &str, item: &Item) -> Option<Matcher> {
        let name = self.text(key, item)?;
        let java = self.language == Language::Java;
        let (fits, wanted) = if java {
            (qualified(name), "is a fully qualified name like `java.util.Date`")
        } else {
            (plain(name), "of a typescript rule is a type's name like `Promise`")
        };
        if !fits {
            return self.problem(item.at, format!("`{key}` {wanted}, not `{name}`"));
        }
        let name = if java { name.replace('$', ".") } else { name.to_string() };
        Some(match key {
            "annotated" => Matcher::Annotated(name),
            _ => Matcher::Type {
                name,
                exact: key == "type",
            },
        })
    }

    fn list(&mut self, key: &str, item: &Item) -> Option<Vec<Matcher>> {
        let Value::List(items) = &item.value else {
            return self.problem(
                item.at,
                format!("`{key}` must be a list of matchers, not {}", item.describe()),
            );
        };
        if items.is_empty() {
            return self.problem(item.at, format!("`{key}` needs at least one matcher"));
        }
        let read: Vec<_> = items.iter().map(|item| self.matcher(item)).collect();
        read.into_iter().collect()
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
