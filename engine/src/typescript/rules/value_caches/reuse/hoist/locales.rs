//! The language tags and time zones the `Intl` constructors take: `IsStructurallyValidLanguageTag` of ECMA-402, without
//! the rare transformed content (`-t-`) and private use (`-x-`) parts, and the names of the time zone database.
use super::literals::Literal;
use crate::time_zones::TIME_ZONE_IDS;
use regex::Regex;
use std::sync::LazyLock;

static LANGUAGE_TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        "(?i)^(?:[a-z]{2,3}|[a-z]{5,8})(?:-[a-z]{4})?(?:-(?:[a-z]{2}|[0-9]{3}))?\
         ((?:-(?:[a-z0-9]{5,8}|[0-9][a-z0-9]{3}))*)\
         (?:-u(?:-[a-z0-9]{3,8})*(?:-[a-z0-9][a-z](?:-[a-z0-9]{3,8})*)*)?$",
    )
    .expect("pattern")
});
static OFFSET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[+-](?:[01][0-9]|2[0-3])(?::?[0-5][0-9])?$").expect("pattern"));

fn has_repeated_part(variants: &str) -> bool {
    let mut parts: Vec<String> = variants
        .split('-')
        .filter(|part| !part.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let written = parts.len();
    parts.sort();
    parts.dedup();
    parts.len() != written
}

fn is_language_tag(tag: &str) -> bool {
    tag.is_ascii()
        && LANGUAGE_TAG.captures(tag).is_some_and(|parts| {
            !tag.ends_with("-u") && !parts.get(1).is_some_and(|found| has_repeated_part(found.as_str()))
        })
}

/// A language tag, or a list of at least one.
pub fn is_locale_list(value: &Literal) -> bool {
    match value {
        Literal::Text(tag) => is_language_tag(tag),
        Literal::List(tags) => !tags.is_empty() && tags.iter().all(|tag| tag.text().is_some_and(is_language_tag)),
        _ => false,
    }
}

pub fn is_time_zone(name: &str) -> bool {
    OFFSET.is_match(name) || TIME_ZONE_IDS.iter().any(|zone| zone.eq_ignore_ascii_case(name))
}
