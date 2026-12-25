//! A regular expression a call compiles, and whether it compiles.
use super::constants::Constants;
use super::text::{Reader, Text};
use crate::rust::rules::crates::{model_of, resolved};
use crate::rust::rules::support::{View, arguments, callee, receiver};

/// The functions that take a pattern or, for a set, a list of them, without the `::new` they end in.
const SINGLE: &[&str] = &["regex::Regex", "regex::RegexBuilder"];
const SINGLE_BYTES: &[&str] = &["regex::bytes::Regex", "regex::bytes::RegexBuilder"];
const SET: &[&str] = &["regex::RegexSet", "regex::RegexSetBuilder"];
const SET_BYTES: &[&str] = &["regex::bytes::RegexSet", "regex::bytes::RegexSetBuilder"];

#[derive(Clone, Copy, PartialEq)]
enum Engine {
    Text,
    Bytes,
    Backtracking,
}

pub struct Pattern {
    engine: Engine,
    tables: Tables,
    texts: Vec<Text>,
    /// What a builder sets before it builds.
    options: Vec<(String, bool)>,
}

macro_rules! built {
    ($builder:expr, $options:expr) => {{
        let mut builder = $builder;
        for (name, on) in $options {
            match name.as_str() {
                "unicode" => builder.unicode(*on),
                "case_insensitive" => builder.case_insensitive(*on),
                "multi_line" => builder.multi_line(*on),
                "dot_matches_new_line" => builder.dot_matches_new_line(*on),
                "crlf" => builder.crlf(*on),
                "swap_greed" => builder.swap_greed(*on),
                "ignore_whitespace" => builder.ignore_whitespace(*on),
                "octal" => builder.octal(*on),
                _ => return false,
            };
        }
        builder.build().is_ok()
    }};
}

/// The Unicode tables the package compiles the crate with; without them a pattern that needs one does not compile.
#[derive(Clone, Copy)]
struct Tables {
    all: bool,
    classes: bool,
    letters: bool,
}

impl Tables {
    /// The tables of a crate, `None` for another package under its name.
    fn of(view: &View, name: &str) -> Option<Tables> {
        let model = model_of(view.file);
        let Some(found) = model.dependency(name) else {
            return Some(Tables {
                all: true,
                classes: true,
                letters: true,
            });
        };
        let has = |feature: &str| found.features.iter().any(|given| given == feature);
        let all = found.default_features || has("unicode") || has("default");
        (!found.elsewhere).then(|| Tables {
            all,
            classes: has("unicode-perl"),
            letters: has("unicode-case"),
        })
    }

    fn hold(self, text: &str, options: &[(String, bool)]) -> bool {
        let mut letters = text.chars();
        let mut escaped = Vec::new();
        while let Some(letter) = letters.next() {
            if letter == '\\' {
                escaped.extend(letters.next());
            }
        }
        let property = escaped.iter().any(|letter| matches!(letter, 'p' | 'P'));
        let class = escaped.iter().any(|letter| "wWdDsSbB".contains(*letter));
        let flagged = |group: &str| group.split([':', ')']).next().is_some_and(|flags| flags.contains('i'));
        let either_case =
            text.split("(?").skip(1).any(flagged) || options.iter().any(|(name, _)| name == "case_insensitive");
        self.all || !(property || class && !self.classes || either_case && !self.letters)
    }
}

impl Pattern {
    /// The pattern of `Regex::new(..)`, or of the builder whose `build()` this is.
    pub fn of(view: &View, made: u32) -> Option<Pattern> {
        if callee(view, made) == Some("ok") {
            return Pattern::of(view, receiver(view, made)?);
        }
        let (mut root, mut options) = (made, Vec::new());
        if callee(view, made) == Some("build") {
            root = receiver(view, made)?;
        }
        while let Some(inner) = receiver(view, root) {
            let on = arguments(view, root)
                .first()
                .map(|given| view.text(*given))
                .filter(|_| root != made)?;
            options.push((callee(view, root)?.to_string(), on.parse().ok()?));
            root = inner;
        }
        options.reverse();
        let path = resolved(view, root).filter(|_| view.kind(root) == "call_expression")?;
        let path = path.strip_suffix("::new")?;
        if path.ends_with("Builder") == (root == made) {
            return None;
        }
        let tables = Tables::of(view, path.split("::").next()?)?;
        let (given, reader) = (*arguments(view, root).first()?, Reader::new(view));
        let single = || reader.read(given).map(|text| vec![text]);
        let (engine, texts) = match path {
            "fancy_regex::Regex" => (Engine::Backtracking, single()),
            _ if SINGLE.contains(&path) => (Engine::Text, single()),
            _ if SINGLE_BYTES.contains(&path) => (Engine::Bytes, single()),
            _ if SET.contains(&path) => (Engine::Text, listed(view, &reader, given)),
            _ if SET_BYTES.contains(&path) => (Engine::Bytes, listed(view, &reader, given)),
            _ => return None,
        };
        Some(Pattern {
            engine,
            tables,
            texts: texts?,
            options,
        })
    }

    pub fn compiles(&self, constants: &Constants) -> bool {
        let texts: Option<Vec<String>> = self.texts.iter().map(|text| constants.text(text)).collect();
        let held = |texts: &Vec<String>| texts.iter().all(|text| self.tables.hold(text, &self.options));
        let Some(texts) = texts.filter(held) else { return false };
        match self.engine {
            Engine::Text => built!(regex::RegexSetBuilder::new(&texts), &self.options),
            Engine::Bytes => built!(regex::bytes::RegexSetBuilder::new(&texts), &self.options),
            Engine::Backtracking => texts.iter().all(|text| fancy_regex::Regex::new(text).is_ok()),
        }
    }
}

/// The patterns of a list written out where the set is made.
fn listed(view: &View, reader: &Reader, given: u32) -> Option<Vec<Text>> {
    let inner = if view.kind(given) == "reference_expression" {
        *view.children(given).last()?
    } else {
        given
    };
    let list = match view.kind(inner) {
        "array_expression" => inner,
        "macro_invocation" if view.text(view.field(inner, "macro")?) == "vec" => {
            view.children(inner)
                .iter()
                .copied()
                .find(|part| view.kind(*part) == "token_tree")?
        }
        _ => return None,
    };
    let repeats = view.marks(list).contains("repeat") || view.marks(list).contains(';');
    view.children(list)
        .iter()
        .map(|part| reader.read(*part))
        .collect::<Option<_>>()
        .filter(|_| !repeats)
}
