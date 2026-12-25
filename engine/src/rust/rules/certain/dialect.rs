//! What the `regex` or `fancy-regex` a package uses can compile that the engine's own copy can too.
use crate::rust::rules::crates::{major_minor, model_of};
use crate::rust::rules::support::View;

/// The `regex` version from which on the syntax is that of the engine's copy: 1.8 to 1.10 added `(?<name>..)`, the
/// word boundaries `\b{start}` and `\<`, the flag `R` and escapes of more punctuation.
const SAME_SYNTAX: (u64, u64) = (1, 10);
/// The letters and the punctuation every version takes after a backslash.
const ESCAPES: &str = r"dDwWsSbBpPAznrtfvaxuU\.+*?()|[]{}^$#&-~";

/// The Unicode tables and the syntax of the crate a package compiles its patterns with.
#[derive(Clone, Copy)]
pub struct Dialect {
    all: bool,
    classes: bool,
    letters: bool,
    old: bool,
}

/// The letters after a backslash, each with the text behind it.
fn escapes(text: &str) -> Vec<(char, &str)> {
    let mut found = Vec::new();
    let mut letters = text.chars();
    while let Some(letter) = letters.next() {
        if letter == '\\' {
            found.extend(letters.next().map(|escaped| (escaped, letters.as_str())));
        }
    }
    found
}

fn groups(text: &str) -> impl Iterator<Item = &str> {
    text.split("(?").skip(1)
}

fn sets(group: &str, flag: char) -> bool {
    let flags = group.split([':', ')', '<', '=', '!']).next().unwrap_or_default();
    !flags.starts_with('P') && flags.contains(flag)
}

impl Dialect {
    /// The dialect of a crate, `None` for another package under its name or for two versions of it.
    pub fn of(view: &View, name: &str) -> Option<Dialect> {
        let model = model_of(view.file);
        let package = name.replace('_', "-");
        if model.depends_on_many(&package) {
            return None;
        }
        let Some(found) = model.dependency(name).or_else(|| model.dependency(&package)) else {
            return Some(Dialect {
                all: true,
                classes: true,
                letters: true,
                old: false,
            });
        };
        let has = |feature: &str| found.features.iter().any(|given| given == feature);
        let version = found.version.as_deref().and_then(major_minor);
        (!found.elsewhere).then(|| Dialect {
            all: found.default_features || has("unicode") || has("default"),
            classes: has("unicode-perl"),
            letters: has("unicode-case"),
            old: package == "regex" && version.is_some_and(|version| version < SAME_SYNTAX),
        })
    }

    /// Whether the crate reads a pattern the engine's copy reads.
    pub fn reads(self, text: &str, options: &[(String, bool)]) -> bool {
        self.has_tables(text, options) && (!self.old || in_every_version(text))
    }

    fn has_tables(self, text: &str, options: &[(String, bool)]) -> bool {
        let escaped = escapes(text);
        let property = escaped.iter().any(|(letter, _)| matches!(letter, 'p' | 'P'));
        let class = escaped.iter().any(|(letter, _)| "wWdDsSbB".contains(*letter));
        let either_case = groups(text).any(|group| sets(group, 'i'))
            || options.iter().any(|(name, on)| *on && name == "case_insensitive");
        self.all || !(property || class && !self.classes || either_case && !self.letters)
    }
}

fn in_every_version(text: &str) -> bool {
    let escaped = escapes(text);
    let plain = |(letter, rest): &(char, &str)| ESCAPES.contains(*letter) && !(*letter == 'b' && rest.starts_with('{'));
    escaped.iter().all(plain) && !groups(text).any(|group| group.starts_with('<') || sets(group, 'R'))
}
