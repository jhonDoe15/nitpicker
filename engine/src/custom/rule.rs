//! One rule file read into a rule, with every problem found on the way.
mod draft;

use super::language::Language;
use super::matcher::metavariables;
use super::matcher::{Matcher, Reader};
use super::tree::{At, Item};
use draft::{Draft, Entries};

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

/// The matchers of a rule file.
struct Matchers<'i> {
    define: Vec<(String, Matcher)>,
    matcher: Option<Matcher>,
    constraints: Vec<(String, Matcher)>,
    /// The `where` map as written.
    wheres: &'i Entries,
}

impl<'i> Matchers<'i> {
    fn read(draft: &mut Draft<'i>, language: Language) -> Matchers<'i> {
        let defines = draft.map("define", &[]);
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
        let matcher = match draft.entry("match") {
            Some((_, item)) => reader.matcher(item),
            None => draft.problems.add(draft.at, "the rule needs `match`".into()),
        };
        let wheres = draft.map("where", &[]);
        let mut constraints = Vec::new();
        for (key, at, item) in wheres {
            let matcher = reader.matcher(item);
            match metavariables::name(key) {
                Some(name) => constraints.extend(matcher.map(|matcher| (name.to_string(), matcher))),
                None => draft
                    .problems
                    .add::<()>(*at, format!("a `where` key is a metavariable like `$ARG`, not `{key}`"))
                    .unwrap_or_default(),
            }
        }
        draft.problems.0.append(&mut reader.problems);
        Matchers {
            define,
            matcher,
            constraints,
            wheres,
        }
    }

    /// The names the match captures. A `define` that refers to itself and a `where` on another name are problems.
    fn captured(&self, draft: &mut Draft) -> Vec<String> {
        if let Some(cycle) = cycle(&self.define) {
            let place = draft.entry_place("define");
            draft
                .problems
                .add::<()>(place, format!("`define` refers to itself: {}", cycle.join(" -> ")));
        }
        let mut captured = Vec::new();
        if let Some(matcher) = &self.matcher {
            captures(matcher, &self.define, &mut Vec::new(), &mut captured);
        }
        for (name, _) in self.constraints.iter().filter(|(name, _)| !captured.contains(name)) {
            let at = self
                .wheres
                .iter()
                .find(|(key, _, _)| metavariables::name(key) == Some(name))
                .map_or(draft.at, |(_, at, _)| *at);
            draft
                .problems
                .add::<()>(at, format!("`${name}` in `where` is captured by no pattern"));
        }
        captured
    }
}

/// Reads the rule a file holds, or every problem with it.
pub fn read(document: &Item) -> Result<Rule, Vec<(At, String)>> {
    let mut draft = Draft::of(document)?;
    let id = draft.id();
    let language = draft.language();
    let message = draft.text("message");
    let severity = draft.severity();
    let labels = draft.texts("labels");
    let [include, exclude] = draft.lists("files", ["include", "exclude"]);
    let [valid, invalid] = draft.lists("examples", ["valid", "invalid"]);
    let Some(language) = language else {
        return Err(draft.problems.0);
    };
    let matchers = Matchers::read(&mut draft, language);
    let captured = matchers.captured(&mut draft);
    let plugin = draft.plugin();
    if let (Some(message), None) = (&message, &plugin) {
        draft.check_message(message, &captured);
    }
    let report = draft.report(&captured);
    match (id, message, severity, matchers.matcher) {
        (Some(id), Some(message), Some(severity), Some(matcher)) if draft.problems.0.is_empty() => Ok(Rule {
            id,
            language,
            message,
            severity,
            labels,
            include,
            exclude,
            matcher,
            define: matchers.define,
            constraints: matchers.constraints,
            report,
            valid,
            invalid,
            at: document.at,
            plugin,
            loaded: None,
        }),
        _ => Err(draft.problems.0),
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
