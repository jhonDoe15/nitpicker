use crate::rust::bindings::Bindings;
use crate::rust::rules::support::View;

const NAMES_NO_TEXT: &[&str] = &[
    "table",
    "schema",
    "column",
    "index",
    "view",
    "database",
    "dbname",
    "db",
    "role",
    "slot",
    "sequence",
    "collection",
    "hash",
    "checksum",
    "digest",
    "uuid",
    "guid",
    "timestamp",
    "interval",
    "hex",
    "collate",
    "charset",
    "locale",
];

const SAYS_LITTLE: &[&str] = &[
    "to",
    "string",
    "as",
    "str",
    "ref",
    "clone",
    "unwrap",
    "name",
    "id",
    "value",
    "text",
    "owned",
    "trim",
    "into",
    "display",
    "lowercase",
    "uppercase",
    "ascii",
    "",
];

const MADE_SAFE: &[&str] = &["tmp", "escaped", "quoted", "sanitized", "sanitised"];

const GENERATED: &[&str] = &["Uuid", "Alphanumeric", "rand::", "rng", "generate", "hex::"];

pub fn holds_no_text(value: &str) -> bool {
    let named = value.to_ascii_lowercase();
    let words: Vec<&str> = named.split(|letter: char| !letter.is_alphanumeric()).collect();
    let subject = words.iter().rfind(|word| !SAYS_LITTLE.contains(word));
    subject.is_some_and(|word| NAMES_NO_TEXT.contains(word)) || words.iter().any(|word| MADE_SAFE.contains(word))
}

pub fn generated(view: &View, bindings: &Bindings, access: u32) -> bool {
    let Some(name) = view.field(access, "field").map(|field| view.text(field)) else {
        return false;
    };
    let made = |value: u32| GENERATED.iter().any(|maker| view.text(value).contains(maker));
    view.all().any(|set| match view.kind(set) {
        "field_initializer" => {
            let named = view.field(set, "field").or_else(|| view.field(set, "name"));
            named.is_some_and(|field| view.text(field) == name) && view.field(set, "value").is_some_and(made)
        }
        "shorthand_field_initializer" if view.text(set) == name => {
            let held = view.children(set).first().and_then(|read| bindings.resolve(*read));
            held.and_then(|held| view.field(held.holder, "value")).is_some_and(made)
        }
        _ => false,
    })
}
