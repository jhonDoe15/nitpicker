//! One rule file read into a rule, with every problem found on the way.
use super::language::{self, Language};
use super::matcher::metavariables;
use super::matcher::{Matcher, Reader};
use super::tree::{At, Item, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug)]
pub struct Rule {
    pub id: String,
    pub language: Language,
    pub message: String,
    pub severity: Severity,
    pub labels: Vec<String>,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub matcher: Matcher,
    pub define: Vec<(String, Matcher)>,
    pub constraints: Vec<(String, Matcher)>,
    pub report: Option<String>,
    pub valid: Vec<String>,
    pub invalid: Vec<String>,
    pub at: At,
    /// The `plugin` key: the path written, relative to the rule file, and where; then the plugin it names.
    pub plugin: Option<(String, At)>,
    pub loaded: Option<std::sync::Arc<super::plugin::Plugin>>,
}

const KEYS: &[&str] = &[
    "$schema", "id", "language", "message", "severity", "labels", "files", "match", "define", "where", "report",
    "examples", "plugin",
];

type Entries = [(String, At, Item)];

fn entry<'e>(entries: &'e Entries, key: &str) -> Option<(&'e At, &'e Item)> {
    entries
        .iter()
        .find(|(name, _, _)| name == key)
        .map(|(_, at, item)| (at, item))
}

struct Problems(Vec<(At, String)>);

impl Problems {
    fn add<T>(&mut self, at: At, message: String) -> Option<T> {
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

/// Reads the rule a file holds, or every problem with it.
pub fn read(document: &Item) -> Result<Rule, Vec<(At, String)>> {
    let mut problems = Problems(Vec::new());
    let Value::Map(entries) = &document.value else {
        return Err(vec![(
            document.at,
            format!("a rule file holds a map of rule keys, not {}", document.describe()),
        )]);
    };
    for (key, at, _) in entries.iter().filter(|(key, _, _)| !KEYS.contains(&key.as_str())) {
        problems.add::<()>(*at, format!("unknown key `{key}`; a rule has {}", KEYS[1..].join(", ")));
    }
    let id = problems.text(entries, "id", document.at);
    if let Some((_, item)) = entry(entries, "id").filter(|_| id.as_deref().is_some_and(|id| !valid_id(id))) {
        problems.add::<()>(
            item.at,
            "`id` is lower-case letters, digits and single dashes, like `no-axios-without-timeout`".into(),
        );
    }
    let language = problems
        .text(entries, "language", document.at)
        .and_then(|name| match Language::named(&name) {
            Some(language) => Some(language),
            None => problems.add(
                entry(entries, "language").map_or(document.at, |(_, item)| item.at),
                format!("`language` is {}, not `{name}`", language::NAMES),
            ),
        });
    let message = problems.text(entries, "message", document.at);
    let severity = match entry(entries, "severity").map(|(_, item)| (item, item.text())) {
        None | Some((_, Some("error"))) => Some(Severity::Error),
        Some((_, Some("warning"))) => Some(Severity::Warning),
        Some((item, _)) => problems.add(item.at, "`severity` is error or warning".into()),
    };
    let labels = problems.texts("labels", entry(entries, "labels").map(|(_, item)| item));
    let files = entry(entries, "files")
        .map(|(_, item)| problems.map("files", item, &["include", "exclude"]))
        .unwrap_or(&[]);
    let include = problems.texts("include", entry(files, "include").map(|(_, item)| item));
    let exclude = problems.texts("exclude", entry(files, "exclude").map(|(_, item)| item));
    let examples = entry(entries, "examples")
        .map(|(_, item)| problems.map("examples", item, &["valid", "invalid"]))
        .unwrap_or(&[]);
    let valid = problems.texts("valid", entry(examples, "valid").map(|(_, item)| item));
    let invalid = problems.texts("invalid", entry(examples, "invalid").map(|(_, item)| item));
    let Some(language) = language else {
        return Err(problems.0);
    };
    let defines = entry(entries, "define")
        .map(|(_, item)| problems.map("define", item, &[]))
        .unwrap_or(&[]);
    let names: Vec<String> = defines.iter().map(|(name, _, _)| name.clone()).collect();
    let mut reader = Reader {
        language,
        defined: &names,
        problems: Vec::new(),
    };
    let define: Vec<_> = defines
        .iter()
        .filter_map(|(name, _, item)| reader.matcher(item).map(|matcher| (name.clone(), matcher)))
        .collect();
    let matcher = match entry(entries, "match") {
        Some((_, item)) => reader.matcher(item),
        None => problems.add(document.at, "the rule needs `match`".into()),
    };
    let wheres = entry(entries, "where")
        .map(|(_, item)| problems.map("where", item, &[]))
        .unwrap_or(&[]);
    let mut constraints = Vec::new();
    for (key, at, item) in wheres {
        let matcher = reader.matcher(item);
        match metavariables::name(key) {
            Some(name) => constraints.extend(matcher.map(|matcher| (name.to_string(), matcher))),
            None => problems
                .add::<()>(*at, format!("a `where` key is a metavariable like `$ARG`, not `{key}`"))
                .unwrap_or_default(),
        }
    }
    problems.0.append(&mut reader.problems);
    if let Some(cycle) = cycle(&define) {
        let place = entries
            .iter()
            .find(|(key, _, _)| key == "define")
            .map_or(document.at, |(_, at, _)| *at);
        problems.add::<()>(place, format!("`define` refers to itself: {}", cycle.join(" -> ")));
    }
    let mut captured = Vec::new();
    if let Some(matcher) = &matcher {
        captures(matcher, &define, &mut Vec::new(), &mut captured);
    }
    let known = |name: &str| captured.iter().any(|seen| seen == name);
    for (name, _) in &constraints {
        if !known(name) {
            let at = wheres
                .iter()
                .find(|(key, _, _)| metavariables::name(key) == Some(name))
                .map_or(document.at, |(_, at, _)| *at);
            problems.add::<()>(at, format!("`${name}` in `where` is captured by no pattern"));
        }
    }
    let plugin =
        entry(entries, "plugin").and_then(|(_, item)| problems.text_of("plugin", item).map(|path| (path, item.at)));
    if let (Some(_), Some((_, item))) = (&plugin, entry(entries, "report")) {
        problems.add::<()>(
            item.at,
            "a plugin rule reports the nodes its plugin names, so it has no `report`".into(),
        );
    }
    if let (Some(message), Some((_, item)), None) = (&message, entry(entries, "message"), &plugin) {
        for (_, name) in metavariables::used(message)
            .into_iter()
            .filter(|(_, name)| !known(name))
        {
            problems.add::<()>(item.at, format!("`${name}` in `message` is captured by no pattern"));
        }
    }
    let report = entry(entries, "report").and_then(|(_, item)| {
        let written = problems.text_of("report", item)?;
        match metavariables::name(&written) {
            Some(name) if known(name) => Some(name.to_string()),
            Some(name) => problems.add(item.at, format!("`report: ${name}` is captured by no pattern")),
            None => problems.add(
                item.at,
                format!("`report` names a metavariable like `$ARG`, not `{written}`"),
            ),
        }
    });
    match (id, message, severity, matcher) {
        (Some(id), Some(message), Some(severity), Some(matcher)) if problems.0.is_empty() => {
            let at = document.at;
            Ok(Rule {
                id,
                language,
                message,
                severity,
                labels,
                include,
                exclude,
                matcher,
                define,
                constraints,
                report,
                valid,
                invalid,
                at,
                plugin,
                loaded: None,
            })
        }
        _ => Err(problems.0),
    }
}

impl Rule {
    /// The node kinds the rule's match can match, or none when it can match any kind; `pattern` gives the kinds
    /// a pattern can match.
    pub fn kinds(&self, pattern: &dyn Fn(&str) -> Option<Vec<String>>) -> Option<Vec<String>> {
        fn of(
            matcher: &Matcher,
            define: &[(String, Matcher)],
            pattern: &dyn Fn(&str) -> Option<Vec<String>>,
        ) -> Option<Vec<String>> {
            match matcher {
                Matcher::Kind(kind) => Some(vec![kind.clone()]),
                Matcher::Pattern(written) => pattern(written),
                Matcher::All(list) => list
                    .iter()
                    .filter_map(|inner| of(inner, define, pattern))
                    .min_by_key(Vec::len),
                Matcher::Any(list) => list
                    .iter()
                    .map(|inner| of(inner, define, pattern))
                    .collect::<Option<Vec<_>>>()
                    .map(|all| all.concat()),
                Matcher::Ref(name) => define
                    .iter()
                    .find(|(defined, _)| defined == name)
                    .and_then(|(_, inner)| of(inner, define, pattern)),
                _ => None,
            }
        }
        of(&self.matcher, &self.define, pattern)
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

/// The metavariables a match binds: those of its patterns and of the `define`s it refers to, but none under `not`.
fn captures<'m>(
    matcher: &'m Matcher,
    define: &'m [(String, Matcher)],
    visited: &mut Vec<&'m str>,
    found: &mut Vec<String>,
) {
    match matcher {
        Matcher::Pattern(pattern) => found.extend(metavariables::captured(pattern)),
        Matcher::All(list) | Matcher::Any(list) => {
            for inner in list {
                captures(inner, define, visited, found);
            }
        }
        Matcher::Relation(_, related) => {
            if let Some(inner) = &related.matcher {
                captures(inner, define, visited, found);
            }
        }
        Matcher::Ref(name) if !visited.contains(&name.as_str()) => {
            visited.push(name);
            if let Some((_, inner)) = define.iter().find(|(defined, _)| defined == name) {
                captures(inner, define, visited, found);
            }
        }
        _ => {}
    }
}

fn refs<'m>(matcher: &'m Matcher, found: &mut Vec<&'m str>) {
    use super::matcher::Stop;
    match matcher {
        Matcher::Ref(name) => found.push(name),
        Matcher::All(list) | Matcher::Any(list) => list.iter().for_each(|inner| refs(inner, found)),
        Matcher::Not(inner) => refs(inner, found),
        Matcher::Relation(_, related) => {
            if let Some(inner) = &related.matcher {
                refs(inner, found);
            }
            if let Stop::At(stop) = &related.stop {
                refs(stop, found);
            }
        }
        _ => {}
    }
}

/// A chain of `define` names that comes back to where it started, if there is one. Each name is followed once.
fn cycle(define: &[(String, Matcher)]) -> Option<Vec<String>> {
    fn visit(
        name: &str,
        define: &[(String, Matcher)],
        path: &mut Vec<String>,
        done: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        if let Some(start) = path.iter().position(|seen| seen == name) {
            let mut found = path[start..].to_vec();
            found.push(name.to_string());
            return Some(found);
        }
        if done.iter().any(|seen| seen == name) {
            return None;
        }
        let (_, matcher) = define.iter().find(|(defined, _)| defined == name)?;
        let mut found = Vec::new();
        refs(matcher, &mut found);
        path.push(name.to_string());
        let result = found.into_iter().find_map(|next| visit(next, define, path, done));
        path.pop();
        done.push(name.to_string());
        result
    }
    let mut done = Vec::new();
    define
        .iter()
        .find_map(|(name, _)| visit(name, define, &mut Vec::new(), &mut done))
}

impl Rule {
    /// Whether a matcher of the rule asks for the node's type, so that a TypeScript rule runs in the typed pass.
    pub fn needs_types(&self) -> bool {
        let defined = self.define.iter().chain(&self.constraints).map(|(_, matcher)| matcher);
        std::iter::once(&self.matcher).chain(defined).any(asks_types)
    }
}

fn asks_types(matcher: &Matcher) -> bool {
    match matcher {
        Matcher::Type { .. } => true,
        Matcher::All(list) | Matcher::Any(list) => list.iter().any(asks_types),
        Matcher::Not(inner) => asks_types(inner),
        Matcher::Relation(_, related) => {
            let stop = match &related.stop {
                super::matcher::Stop::At(inner) => asks_types(inner),
                _ => false,
            };
            stop || related.matcher.as_ref().is_some_and(asks_types)
        }
        _ => false,
    }
}
