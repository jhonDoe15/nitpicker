//! The keys of a rule file as it is read, with every problem found so far.
use super::super::language::{self, Language};
use super::super::matcher::metavariables;
use super::super::tree::{At, Item, Value};
use super::Severity;

const KEYS: &[&str] = &[
    "$schema", "id", "language", "message", "severity", "labels", "files", "match", "define", "where", "report",
    "examples", "plugin",
];

pub type Entries = [(String, At, Item)];

fn entry<'e>(entries: &'e Entries, key: &str) -> Option<(&'e At, &'e Item)> {
    entries
        .iter()
        .find(|(name, _, _)| name == key)
        .map(|(_, at, item)| (at, item))
}

pub struct Problems(pub Vec<(At, String)>);

impl Problems {
    pub fn add<T>(&mut self, at: At, message: String) -> Option<T> {
        self.0.push((at, message));
        None
    }

    fn text(&mut self, entries: &Entries, key: &str, at: At) -> Option<String> {
        match entry(entries, key) {
            None => self.add(at, format!("the rule needs `{key}`")),
            Some((_, item)) => self.text_of(key, item),
        }
    }

    fn text_of(&mut self, key: &str, item: &Item) -> Option<String> {
        match item.text() {
            Some(text) if !text.trim().is_empty() => Some(text.to_string()),
            Some(_) => self.add(item.at, format!("`{key}` is empty")),
            None => self.add(item.at, format!("`{key}` must be a text, not {}", item.describe())),
        }
    }

    fn texts(&mut self, key: &str, item: Option<&Item>) -> Vec<String> {
        let Some(item) = item else { return Vec::new() };
        match &item.value {
            Value::List(items) => items.iter().filter_map(|item| self.text_of(key, item)).collect(),
            _ => self
                .add(
                    item.at,
                    format!("`{key}` must be a list of texts, not {}", item.describe()),
                )
                .unwrap_or_default(),
        }
    }

    fn map<'i>(&mut self, key: &str, item: &'i Item, allowed: &[&str]) -> &'i Entries {
        let Value::Map(entries) = &item.value else {
            return self
                .add(item.at, format!("`{key}` must be a map, not {}", item.describe()))
                .unwrap_or(&[]);
        };
        for (name, at, _) in entries
            .iter()
            .filter(|(name, _, _)| !allowed.is_empty() && !allowed.contains(&name.as_str()))
        {
            self.add::<()>(
                *at,
                format!("unknown key `{name}` in `{key}`; use {}", allowed.join(", ")),
            );
        }
        entries
    }
}

pub struct Draft<'i> {
    entries: &'i Entries,
    /// Where the file starts, for what it leaves out.
    pub at: At,
    pub problems: Problems,
}

impl<'i> Draft<'i> {
    pub fn of(document: &'i Item) -> Result<Draft<'i>, Vec<(At, String)>> {
        let Value::Map(entries) = &document.value else {
            return Err(vec![(
                document.at,
                format!("a rule file holds a map of rule keys, not {}", document.describe()),
            )]);
        };
        let mut problems = Problems(Vec::new());
        for (key, at, _) in entries.iter().filter(|(key, _, _)| !KEYS.contains(&key.as_str())) {
            problems.add::<()>(*at, format!("unknown key `{key}`; a rule has {}", KEYS[1..].join(", ")));
        }
        Ok(Draft {
            entries,
            at: document.at,
            problems,
        })
    }

    pub fn entry(&self, key: &str) -> Option<(&'i At, &'i Item)> {
        entry(self.entries, key)
    }

    pub fn entry_place(&self, key: &str) -> At {
        self.entry(key).map_or(self.at, |(at, _)| *at)
    }

    pub fn text(&mut self, key: &str) -> Option<String> {
        self.problems.text(self.entries, key, self.at)
    }

    pub fn texts(&mut self, key: &str) -> Vec<String> {
        self.problems.texts(key, self.entry(key).map(|(_, item)| item))
    }

    /// The map a key holds, empty when the file leaves the key out.
    pub fn map(&mut self, key: &str, allowed: &[&str]) -> &'i Entries {
        self.entry(key)
            .map_or(&[], |(_, item)| self.problems.map(key, item, allowed))
    }

    /// The two lists of texts that a key's map can hold.
    pub fn lists(&mut self, key: &str, names: [&str; 2]) -> [Vec<String>; 2] {
        let held = self.map(key, &names);
        names.map(|name| self.problems.texts(name, entry(held, name).map(|(_, item)| item)))
    }

    pub fn id(&mut self) -> Option<String> {
        let id = self.text("id");
        let wrong = id.as_deref().is_some_and(|id| !valid_id(id));
        if let Some((_, item)) = self.entry("id").filter(|_| wrong) {
            self.problems.add::<()>(
                item.at,
                "`id` is lower-case letters, digits and single dashes, like `no-axios-without-timeout`".into(),
            );
        }
        id
    }

    pub fn language(&mut self) -> Option<Language> {
        let name = self.text("language")?;
        Language::named(&name).or_else(|| {
            let at = self.entry("language").map_or(self.at, |(_, item)| item.at);
            self.problems
                .add(at, format!("`language` is {}, not `{name}`", language::NAMES))
        })
    }

    pub fn severity(&mut self) -> Option<Severity> {
        let Some((_, item)) = self.entry("severity") else {
            return Some(Severity::Error);
        };
        match item.text() {
            Some("error") => Some(Severity::Error),
            Some("warning") => Some(Severity::Warning),
            _ => self.problems.add(item.at, "`severity` is error or warning".into()),
        }
    }

    pub fn plugin(&mut self) -> Option<(String, At)> {
        let (_, item) = self.entry("plugin")?;
        let path = self.problems.text_of("plugin", item)?;
        if let Some((_, report)) = self.entry("report") {
            self.problems.add::<()>(
                report.at,
                "a plugin rule reports the nodes its plugin names, so it has no `report`".into(),
            );
        }
        Some((path, item.at))
    }

    /// A metavariable in the message that no pattern captures is a problem.
    pub fn check_message(&mut self, message: &str, captured: &[String]) {
        let Some((_, item)) = self.entry("message") else { return };
        for (_, name) in metavariables::used(message) {
            if !captured.iter().any(|known| *known == *name) {
                self.problems
                    .add::<()>(item.at, format!("`${name}` in `message` is captured by no pattern"));
            }
        }
    }

    pub fn report(&mut self, captured: &[String]) -> Option<String> {
        let (_, item) = self.entry("report")?;
        let written = self.problems.text_of("report", item)?;
        match metavariables::name(&written) {
            Some(name) if captured.iter().any(|known| known == name) => Some(name.to_string()),
            Some(name) => self
                .problems
                .add(item.at, format!("`report: ${name}` is captured by no pattern")),
            None => self.problems.add(
                item.at,
                format!("`report` names a metavariable like `$ARG`, not `{written}`"),
            ),
        }
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('-').all(|part| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit())
        })
}
