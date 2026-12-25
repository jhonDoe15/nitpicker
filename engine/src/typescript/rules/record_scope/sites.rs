//! `query-sites.mts` and `project-index.mts`: ORM reads and writes filtered by an object literal, and the owner
//! fields the project's queries on each model carry.
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::program_index::nodes::{descendants, key_name, member_name};
use crate::typescript::rules::program_index::{each_file, percent, project_sources};
use crate::typescript::rules::queries::js_patterns::{Folded, js_pattern};
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::tables::kind as k;
use regex::Regex;
use std::sync::LazyLock;

const OWNER_WORDS: &str =
    "organization|org|environment|team|user|subscriber|tenant|project|workspace|account|owner|customer|company|creator";
const METHODS: [&str; 16] = [
    "find",
    "findOne",
    "findFirst",
    "findUnique",
    "findFirstOrThrow",
    "findUniqueOrThrow",
    "findOneOrFail",
    "findOneBy",
    "findOneAndUpdate",
    "findOneAndDelete",
    "update",
    "updateOne",
    "updateMany",
    "delete",
    "deleteOne",
    "deleteMany",
];
const OPTION_KEYS: [&str; 9] = [
    "data",
    "select",
    "include",
    "orderBy",
    "order",
    "take",
    "skip",
    "cursor",
    "relations",
];
const COMBINATORS: [&str; 7] = ["AND", "OR", "NOT", "$and", "$or", "$nor", "$not"];
const WHERE: &str = "where";
const MIN_QUERIES: usize = 5;
const MIN_SHARE: f64 = 0.75;
const TEST_FOLDERS: &str = "test|tests|__tests__|__mocks__|test-support|e2e|fixtures|__fixtures__|migrations|seeds?";

static OWNER: LazyLock<Regex> = LazyLock::new(|| js_pattern(&format!("^_?(?:{OWNER_WORDS})(?:_?id)?$"), true));
static ID: LazyLock<Regex> = LazyLock::new(|| js_pattern("(?:^|_)id$|Id$|^uuid$", false));
pub static TEST_PATH: LazyLock<Regex> = LazyLock::new(|| {
    js_pattern(
        &format!(r"(?:^|/)(?:{TEST_FOLDERS})/|\.(?:test|spec|e2e-spec)\.[^/]+$"),
        false,
    )
});

pub fn is_owner_field(name: &str) -> bool {
    OWNER.is_match(&Folded::of(name).text)
}

pub fn is_id_field(name: &str) -> bool {
    ID.is_match(name) && !is_owner_field(name)
}

/// `fieldKey`.
pub fn field_key(name: &str) -> String {
    name.to_lowercase().replace('_', "")
}

pub struct Entry {
    pub name: String,
    pub value: Option<At>,
}

pub struct Site {
    pub call: At,
    pub model: String,
    pub label: String,
    pub entries: Vec<Entry>,
}

fn entries_of(filter: &At) -> Option<Vec<Entry>> {
    let mut entries = Vec::new();
    for property in filter.listed("properties") {
        let assigned = property.is(k::PROPERTY_ASSIGNMENT);
        let shorthand = property.is(k::SHORTHAND_PROPERTY_ASSIGNMENT);
        let name = property.child("name").filter(|_| assigned || shorthand);
        let key = name
            .as_ref()
            .and_then(key_name)
            .filter(|key| !COMBINATORS.contains(&key.as_str()))?;
        let value = if assigned { property.child("initializer") } else { name };
        entries.push(Entry { name: key, value });
    }
    (!entries.is_empty()).then_some(entries)
}

fn assigned_key(property: &At) -> Option<String> {
    if property.is(k::PROPERTY_ASSIGNMENT) {
        property.child("name").as_ref().and_then(key_name)
    } else {
        None
    }
}

fn filter_of(argument: &At) -> Option<At> {
    if !argument.is(k::OBJECT_LITERAL_EXPRESSION) {
        return None;
    }
    let properties = argument.listed("properties");
    if let Some(found) = properties
        .iter()
        .find(|property| assigned_key(property).as_deref() == Some(WHERE))
    {
        return found
            .child("initializer")
            .filter(|value| value.is(k::OBJECT_LITERAL_EXPRESSION));
    }
    let options = properties
        .iter()
        .any(|property| OPTION_KEYS.contains(&assigned_key(property).unwrap_or_default().as_str()));
    (!options).then(|| argument.clone())
}

fn model_of(receiver: &At) -> Option<String> {
    if receiver.is(k::IDENTIFIER) {
        return receiver.text();
    }
    member_name(receiver)
}

fn site_of(node: &At) -> Option<Site> {
    let callee = node
        .child("expression")
        .filter(|callee| node.is(k::CALL_EXPRESSION) && callee.is(k::PROPERTY_ACCESS_EXPRESSION))?;
    let model = callee.child("expression").as_ref().and_then(model_of);
    let entries = node
        .listed("arguments")
        .first()
        .and_then(filter_of)
        .as_ref()
        .and_then(entries_of)?;
    let method = member_name(&callee).unwrap_or_default();
    let model = model.filter(|_| METHODS.contains(&method.as_str()))?;
    Some(Site {
        call: node.clone(),
        model: model.to_lowercase(),
        label: model,
        entries,
    })
}

/// `sitesIn`.
pub fn sites_in(root: &At) -> Vec<Site> {
    descendants(root).iter().filter_map(site_of).collect()
}

/// The owner fields seen on each model's queries: the spelling first seen and how many queries carry it.
#[derive(Default)]
pub struct Index {
    models: Vec<(String, usize, Vec<(String, String, usize)>)>,
}

impl Index {
    fn add(&mut self, site: &Site) {
        let at = self
            .models
            .iter()
            .position(|(model, ..)| *model == site.model)
            .unwrap_or_else(|| {
                self.models.push((site.model.clone(), 0, Vec::new()));
                self.models.len() - 1
            });
        let (_, total, fields) = &mut self.models[at];
        *total += 1;
        for entry in site.entries.iter().filter(|entry| is_owner_field(&entry.name)) {
            let key = field_key(&entry.name);
            match fields.iter_mut().find(|(known, ..)| *known == key) {
                Some(field) => field.2 += 1,
                None => fields.push((key, entry.name.clone(), 1)),
            }
        }
    }

    /// `conventionsOf`: the fields at least three in four of the model's queries carry, with their share.
    pub fn conventions(&self, model: &str) -> Vec<(String, u32)> {
        let Some((_, total, fields)) = self.models.iter().find(|(known, ..)| known == model) else {
            return Vec::new();
        };
        if *total < MIN_QUERIES {
            return Vec::new();
        }
        fields
            .iter()
            .filter(|(_, _, count)| *count as f64 / *total as f64 >= MIN_SHARE)
            .map(|(_, name, count)| (name.clone(), percent(*count, *total)))
            .collect()
    }
}

/// `buildIndex`: every site of every project source file.
pub fn build(types: &mut Types) -> Index {
    let files = project_sources(types, &TEST_PATH);
    let mut index = Index::default();
    each_file(types, &files, |_, root| {
        for site in sites_in(&root) {
            index.add(&site);
        }
    });
    index
}
