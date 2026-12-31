use std::sync::LazyLock;

use regex::Regex;

use super::queries::{Repository, Target};
use super::source::Source;

pub static SUPERTYPES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\b)interface\s+([A-Za-z0-9_]+)(?-u:\b)[^{;]+?(?-u:\b)extends\s+([^\s{][^{]*)\{")
        .expect("a valid pattern")
});
static LITERAL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#""""(?s:.*?)"""|"(?:[^"\\\n]|\\[^\n\r\x{2028}\x{2029}])*""#).expect("a valid pattern")
});
static NATIVE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?-u:\b)nativeQuery\s*=\s*true(?-u:\b)|@(?:[A-Za-z0-9_.]*\.)?NativeQuery(?-u:\b)",
        r"|(?-u:\b)createNativeQuery\s*\("
    ))
    .expect("a valid pattern")
});
static BULK_CALL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u:\b)findAll(?:ById(?:InBatch)?)?\s*\(|::\s*findAll(?-u:\b)|(?-u:\b)findBy\s*\(")
        .expect("a valid pattern")
});

pub fn literals(text: &str) -> Vec<&str> {
    LITERAL.find_iter(text).map(|found| found.as_str()).collect()
}

/// The patterns that look for one entity, compiled once for all source files.
pub struct Checks {
    class_literal: Regex,
    query_type: Regex,
    native_name: Regex,
    typed_repository: Regex,
    getter: Regex,
}

fn loads_by_class(before: &str) -> bool {
    let Some(call) = before.trim_end().strip_suffix('(') else {
        return false;
    };
    let call = call.trim_end();
    ["find", "getReference", "getLogger"].iter().any(|name| {
        call.strip_suffix(name)
            .is_some_and(|rest| !rest.ends_with(|last: char| last.is_ascii_alphanumeric() || last == '_'))
    })
}

impl Checks {
    pub fn of(target: &Target) -> Option<Checks> {
        let name = regex::escape(target.entity);
        let table = regex::escape(target.table);
        let getter = [
            r"@\s*(?:[A-Za-z0-9_.]*\.)?(?:OneToMany|ManyToOne|OneToOne|ManyToMany)(?-u:\b)(?:\s*\([^()]*\))?",
            &format!(r"[^;{{}}=]*?(?-u:\b){name}(?-u:\b)[^;{{}}=()]*?(?-u:\b)(?:get|is)[A-Za-z0-9_]+\s*\("),
        ]
        .concat();
        Some(Checks {
            class_literal: Regex::new(&format!(r"(?-u:\b){name}(?:\.class|::class)(?-u:\b)")).ok()?,
            query_type: Regex::new(&format!(r"(?-u:\b)Q{name}(?-u:\b)")).ok()?,
            native_name: Regex::new(&format!(r"(?i)(?-u:\b)(?:{name}|{table})(?-u:\b)")).ok()?,
            typed_repository: Regex::new(&format!(r"Repository\s*<\s*(?:[A-Za-z0-9_.]*\.)?{name}\s*,")).ok()?,
            getter: Regex::new(&getter).ok()?,
        })
    }

    pub fn names_entity(&self, source: &Source, literals: &[&str]) -> bool {
        let text = &source.text;
        let class_literal = self
            .class_literal
            .find_iter(text)
            .any(|found| !loads_by_class(&text[..found.start()]));
        class_literal
            || self.query_type.is_match(text)
            || (NATIVE.is_match(text) && self.native_name.is_match(&literals.join(" ")))
    }

    pub fn used_directly(&self, source: &Source) -> bool {
        let outside_clauses = SUPERTYPES.replace_all(&source.text, " ");
        self.typed_repository.is_match(&outside_clauses) || self.getter.is_match(&source.text)
    }
}

pub fn read_in_bulk(repository: &Repository, sources: &[Source]) -> Option<bool> {
    let name = regex::escape(&repository.name);
    let declared = Regex::new(&format!(r"(?-u:\b){name}\s+([A-Za-z0-9_]+)")).ok()?;
    let mut holders: Vec<String> = sources
        .iter()
        .filter(|source| source.text.contains(&repository.name))
        .flat_map(|source| {
            declared
                .captures_iter(&source.text)
                .map(|found| regex::escape(&found[1]))
        })
        .collect();
    holders.sort_unstable();
    holders.dedup();
    let names = if holders.is_empty() {
        name.clone()
    } else {
        holders.join("|")
    };
    let held = Regex::new(&format!(
        r"(?-u:\b)(?:{names})\s*(?:\(\s*\))?\s*(?:\.\s*(?:findAll|findBy)[A-Za-z0-9_]*\s*\(|::\s*findAll)"
    ))
    .ok()?;
    let named = Regex::new(&format!(r"(?-u:\b){name}(?-u:\b)")).ok()?;
    Some(sources.iter().any(|source| {
        (named.is_match(&source.text) && BULK_CALL.is_match(&source.text)) || held.is_match(&source.text)
    }))
}
