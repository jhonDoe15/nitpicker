//! The package that a module specifier names, as far as the code spells it out.
use super::super::paths::text::{Tail, Text};

pub struct PackageName {
    start: String,
    /// What the name ends with after a part that a run adds; nothing when `start` is the whole name.
    open: Option<String>,
}

/// The name of the package in a specifier such as `@scope/name/part.js`, and whether a slash ends it.
fn split(specifier: &str) -> (&str, bool) {
    let own = if specifier.starts_with('@') {
        specifier.find('/').map_or(specifier.len(), |at| at + 1)
    } else {
        0
    };
    match specifier[own..].find('/') {
        Some(at) => (&specifier[..own + at], true),
        None => (specifier, false),
    }
}

impl PackageName {
    pub fn of(text: &Text) -> Option<PackageName> {
        let is_path = text.fixed.starts_with(['.', '/', '#']) || text.fixed.contains([':', '\\', ' ', '\n']);
        if text.start.is_some() || text.from_process || text.fixed.is_empty() || is_path {
            return None;
        }
        let (name, is_whole) = split(&text.fixed);
        let end = match text.tail {
            _ if is_whole => None,
            Tail::None => None,
            Tail::Name => Some(split(&text.end).0.to_string()),
            Tail::Deep => Some(String::new()),
        };
        (name != "@").then(|| PackageName {
            start: name.to_string(),
            open: end,
        })
    }

    pub fn stands_for(&self, package: &str) -> bool {
        match &self.open {
            None => package == self.start,
            Some(end) => package
                .strip_prefix(self.start.as_str())
                .is_some_and(|rest| !rest.is_empty() && rest.ends_with(end.as_str())),
        }
    }
}
