use super::skipped::UnreadableSkippedField;
use super::untagged::ShadowedUntaggedVariant;
use crate::rust::rules::{lines, messages, places};

const UNTAGGED: &str = r#"
use serde::{Deserialize, Serialize};
use serde_json::Value;
use serde_json as json;
use other::Payload;
#[derive(Deserialize)]
#[serde(untagged)]
enum Event {
    Basic { id: u64 },
    Detailed { id: u64, detail: String }, // hit: earlier fields are a subset
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Ordered {
    Detailed { id: u64, detail: String },
    Basic { id: u64 },
}
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Typed {
    Small { id: u32 },
    Large { id: u64, extra: u8 }, // types differ in text
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Defaulted {
    Short { id: u64 },
    Long {
        #[serde(default)]
        id: u64,
        more: u8,
    }, // the later variant may miss `id`
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Renamed {
    Short { #[serde(rename = "key")] id: u64 },
    Long { key: u64, more: u8 }, // hit: same key after `rename`
}
#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
enum Strict {
    Basic { id: u64 },
    Detailed { id: u64, detail: String }, // the earlier variant refuses `detail`
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Loose {
    Raw(Value), // hit: catch-all before other variants
    Number(u64),
}
#[derive(Deserialize)]
#[serde(untagged)]
enum CatchAllLast {
    Number(u64),
    Raw(json::Value),
}
#[derive(Deserialize)]
struct Head { id: u64 }
#[derive(Deserialize)]
#[serde(untagged)]
enum Wrapped {
    Short(Head),
    Full { id: u64, body: String }, // hit: the wrapped struct of this file is a subset
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Elsewhere {
    Short(Payload),
    Full { id: u64, body: String }, // `Payload` is written in another file
}
#[derive(Deserialize)]
#[serde(tag = "kind")]
enum Tagged {
    Basic { id: u64 },
    Detailed { id: u64, detail: String }, // not untagged
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Ignored {
    Anything(serde::de::IgnoredAny), // hit: catch-all written in full
    Named { id: u64 },
    Nothing,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum OnlyUnitAfter {
    Raw(Value),
    Nothing, // a unit variant after a catch-all is left out
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Optional {
    Short { id: u64, note: Option<String>, #[serde(skip)] cache: u8 },
    Long { id: u64, note: Option<String>, more: u8 }, // hit: optional in both
}
#[derive(Deserialize)]
#[serde(untagged)]
enum ExtraOptional {
    Short { id: u64, note: Option<String> },
    Long { id: u64, more: u8 }, // the later variant may hold `note` of another type
}
#[derive(Deserialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
enum CamelFields {
    Short { user_id: u64 },
    Long { user_id: u64, more: u8 }, // hit: the same rule renames both
}
#[derive(Deserialize)]
#[serde(untagged)]
enum CamelVariant {
    #[serde(rename_all = "camelCase")]
    Short { user_id: u64 },
    Long { userId: u64, more: u8 }, // keys under different rules are not compared
}
#[derive(Deserialize)]
#[serde(untagged)]
enum SkippedVariant {
    #[serde(skip_deserializing)]
    Basic { id: u64 },
    Detailed { id: u64, detail: String }, // serde never tries `Basic`
}
struct Manual { id: u64 }
#[derive(Deserialize)]
struct Page<T> { id: u64, items: Vec<T> }
#[derive(Deserialize)]
enum Kind { A }
#[derive(Deserialize)]
#[serde(untagged)]
enum Unknown {
    Hand(Manual),
    Generic(Page),
    Listed(Vec<u8>),
    Kinds(Kind),
    Pair(u64, u64),
    #[serde(deserialize_with = "lenient")]
    Lenient(Value),
    #[serde(deserialize_with = "custom")]
    Custom { id: u64 },
    Aliased { #[serde(alias = "key")] id: u64 },
    Full { id: u64, body: String }, // no earlier variant can be read as an object
}
#[derive(Serialize)]
#[serde(untagged)]
enum WrittenOnly {
    Basic { id: u64 },
    Detailed { id: u64, detail: String }, // only written, never read
}
#[derive(Deserialize)]
#[serde(untagged)]
struct NotAnEnum { id: u64 }
#[cfg(test)]
mod tests {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Event { Basic { id: u64 }, Detailed { id: u64, detail: String } }
}
"#;

#[test]
fn untagged_variants_an_earlier_variant_always_wins_are_reported() {
    let found = lines(&ShadowedUntaggedVariant, "src/a.rs", UNTAGGED);
    assert_eq!(found, [10, 38, 49, 64, 81, 95, 107]);
    let found = messages(&ShadowedUntaggedVariant, UNTAGGED);
    let first = "`Detailed` is never produced: serde tries `Basic` first";
    assert!(found[0].contains(first), "{}", found[0]);
    assert!(found[2].contains("`Raw` reads any input"), "{}", found[2]);
    assert!(found[2].contains("(`Number`)"), "{}", found[2]);
    assert!(found[4].contains("(`Named`)"), "{}", found[4]);
}

const IMPORTS: &str = r#"
use serde_json::{self, Value as Json};
use toml::{value::{Value}};
use toml::*;
mod a { use crate::Shared; }
mod b { use other::Shared; }
#[derive(Deserialize)]
#[serde(untagged)]
enum Aliased { Raw(Json), Number(u64) }
#[derive(Deserialize)]
#[serde(untagged)]
enum ThroughSelf { Raw(serde_json::Value), Number(u64) }
#[derive(Deserialize)]
#[serde(untagged)]
enum Nested { Raw(Value), Number(u64) }
#[derive(Deserialize)]
#[serde(untagged)]
enum Twice { Raw(Shared), Number(u64) }
"#;

#[test]
fn catch_all_types_are_found_through_the_files_use_lines() {
    assert_eq!(lines(&ShadowedUntaggedVariant, "src/a.rs", IMPORTS), [9, 12, 15]);
}

const SKIPPED: &str = r#"
use serde::{Deserialize, Serialize};
#[derive(Serialize, Deserialize)] #[allow(dead_code)]
struct Record {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tags: Vec<String>, // hit
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    kept: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    #[serde(default)]
    name: String,
    #[serde(skip_serializing_if = "is_zero")]
    count: u32, // hit
    #[serde(skip_serializing_if = "Extra::is_empty")]
    extra: Extra,
    #[serde(skip_serializing_if = "Inner::is_empty")]
    inner: Inner, // hit: a derived struct of this file
    #[serde(skip_serializing_if = "Option::is_none", with = "stamp")]
    stamp: Option<u64>, // hit: read through `with`
    #[serde(skip_serializing_if = "Vec::is_empty", skip_deserializing)]
    cache: Vec<u8>,
    #[cfg_attr(feature = "serde", serde(default))]
    #[serde(skip_serializing_if = "Vec::is_empty")]
    flagged: Vec<u8>,
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    index: std::collections::HashMap<String, u32>, // hit
    #[serde(skip_serializing_if = "Wrapper::is_none")]
    wrapped: Wrapper,
    #[serde(skip_serializing_if = "Tags::is_empty")]
    listed: crate::Tags,
}
#[derive(Serialize, Deserialize)]
struct Inner { a: u32 }
#[derive(Serialize, Deserialize)]
#[serde(transparent)]
struct Wrapper(Option<u32>);
#[derive(Serialize, Deserialize)]
struct Pair(u32, u32);
#[derive(Serialize, Deserialize)]
struct Generic<T> { #[serde(skip_serializing_if = "is_default")] value: T }
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Defaulted { #[serde(skip_serializing_if = "Vec::is_empty")] tags: Vec<String> }
#[derive(Serialize, Deserialize)]
#[serde(from = "Raw")]
struct Converted { #[serde(skip_serializing_if = "Vec::is_empty")] tags: Vec<String> }
#[derive(Serialize)]
struct Written { #[serde(skip_serializing_if = "Vec::is_empty")] tags: Vec<String> }
#[derive(Serialize, Deserialize)]
enum Message {
    Text { #[serde(skip_serializing_if = "Vec::is_empty")] parts: Vec<String> }, // hit
    #[serde(skip_deserializing)]
    Old { #[serde(skip_serializing_if = "Vec::is_empty")] parts: Vec<String> },
    Ping,
}
#[cfg(test)]
mod tests {
    #[derive(Serialize, Deserialize)]
    struct Probe { #[serde(skip_serializing_if = "Vec::is_empty")] v: Vec<u8> }
}
"#;

#[test]
fn skipped_fields_that_cannot_be_read_back_are_reported() {
    let found = lines(&UnreadableSkippedField, "src/a.rs", SKIPPED);
    assert_eq!(found, [6, 15, 19, 21, 28, 53]);
    let found = messages(&UnreadableSkippedField, SKIPPED);
    let first = "`tags` is left out of the output when `Vec::is_empty` holds";
    assert!(found[0].contains(first), "{}", found[0]);
    assert!(found[0].contains("add `default`"), "{}", found[0]);
}

const ATTRIBUTE_TEXT: &str = r#"
#[derive(Serialize, Deserialize)]
struct Quoted {
    #[serde(rename = "a\"b, c", skip_serializing_if = "Vec::is_empty")]
    first: Vec<u8>, // hit: the comma inside the string does not split the list
    #[serde(rename(serialize = "x", deserialize = "y"), skip_serializing_if = "Vec::is_empty")]
    second: Vec<u8>, // hit
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Split {
    Short { #[serde(rename(serialize = "a", deserialize = "key"))] id: u64 },
    Long { #[serde(rename(serialize = "b"))] key: u64, more: u8 }, // hit: read as `key`
}
"#;

#[test]
fn attribute_lists_are_read_with_strings_and_nested_entries() {
    assert_eq!(lines(&UnreadableSkippedField, "src/a.rs", ATTRIBUTE_TEXT), [5, 7]);
    assert_eq!(lines(&ShadowedUntaggedVariant, "src/a.rs", ATTRIBUTE_TEXT), [13]);
}

const IN_MACROS: &str = r#"
fn setup() {
    wrap!({
        #[derive(Serialize, Deserialize)]
        #[serde(untagged)]
        enum Event {
            Basic { id: u64 },
            Detailed { id: u64, #[serde(skip_serializing_if = "Vec::is_empty")] tags: Vec<u8> },
        }
    });
}
"#;

#[test]
fn findings_inside_macro_arguments_point_at_their_place_in_the_file() {
    assert_eq!(places(&ShadowedUntaggedVariant, IN_MACROS), [(8, 13)]);
    assert_eq!(places(&UnreadableSkippedField, IN_MACROS), [(8, 81)]);
}
