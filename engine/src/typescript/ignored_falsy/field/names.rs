use crate::typescript::support::words::words;

const FLAG_FIRST: [&str; 4] = ["is", "has", "can", "should"];
const WHEN: [&str; 2] = ["last", "date"];
const FLAGS: [&str; 17] = [
    "completed",
    "published",
    "active",
    "enabled",
    "disabled",
    "archived",
    "visible",
    "featured",
    "pinned",
    "available",
    "reached",
    "anonymous",
    "blocked",
    "public",
    "done",
    "hidden",
    "verified",
];
const AMOUNTS: [&str; 5] = ["price", "discount", "stock", "quantity", "position"];
const REQUIRED_AMOUNTS: [&str; 2] = ["discount", "stock"];
const NEVER_ZERO: [&str; 17] = [
    "id", "ids", "limit", "port", "timeout", "year", "age", "size", "take", "duration", "days", "months", "type",
    "phone", "mobile", "zip", "version",
];
const NEVER_ZERO_ANYWHERE: [&str; 5] = ["page", "attempt", "skip", "phone", "zip"];
const PLACES: [&str; 4] = ["latitude", "longitude", "lat", "lng"];
const TEXTS: [&str; 6] = ["description", "note", "notes", "bio", "comment", "comments"];
const CONSENT: [&str; 7] = ["terms", "accept", "accepted", "agree", "agreed", "consent", "policy"];

fn any(words: &[String], known: &[&str]) -> bool {
    words.iter().any(|word| known.contains(&word.as_str()))
}

pub fn is_flag(name: &str) -> bool {
    let words = words(name);
    let first = words
        .first()
        .is_some_and(|first| words.len() > 1 && FLAG_FIRST.contains(&first.as_str()));
    let when = words.first().is_some_and(|first| WHEN.contains(&first.as_str()));
    first || !when && words.last().is_some_and(|last| FLAGS.contains(&last.as_str()))
}

fn ends_in(name: &str, known: &[&str]) -> bool {
    words(name).last().is_some_and(|last| known.contains(&last.as_str()))
}

pub fn is_amount(name: &str) -> bool {
    ends_in(name, &AMOUNTS)
}

pub fn is_quantity(name: &str) -> bool {
    ends_in(name, &["quantity", "qty"])
}

pub fn is_required_amount(name: &str) -> bool {
    ends_in(name, &REQUIRED_AMOUNTS)
}

pub fn is_never_zero(name: &str) -> bool {
    let all = words(name);
    let time = all.len() > 1 && all.last().is_some_and(|last| last == "at") || any(&all, &["timestamp"]);
    time || ends_in(name, &NEVER_ZERO) || any(&all, &NEVER_ZERO_ANYWHERE)
}

pub fn is_place(name: &str) -> bool {
    any(&words(name), &PLACES)
}

pub fn is_text(name: &str) -> bool {
    words(name).last().is_some_and(|last| TEXTS.contains(&last.as_str()))
}

pub fn is_consent(name: &str) -> bool {
    any(&words(name), &CONSENT)
}
