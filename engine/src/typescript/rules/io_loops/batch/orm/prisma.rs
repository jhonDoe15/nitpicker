//! `prismaSchema`: the models, enums and provider of the `schema.prisma` the generated client sits next to, and
//! `prismaKey`, what a model field says about matching rows by it.
use super::columns::{KeyColumn, Scalar};
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

const SCALARS: [&str; 9] = [
    "String", "Int", "BigInt", "Float", "Decimal", "Boolean", "DateTime", "Json", "Bytes",
];
const EXACT_PROVIDERS: [&str; 5] = ["postgresql", "cockroachdb", "sqlite", "mysql", "sqlserver"];
const CASE_FOLDING_PROVIDERS: [&str; 2] = ["mysql", "sqlserver"];
const TEXT_NATIVES: [&str; 2] = ["VarChar", "Text"];
const NUMBER_NATIVES: [&str; 3] = ["Int", "Integer", "SmallInt"];
static BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(model|enum|datasource|view|type)\s+([A-Za-z0-9_]+)\s*\{([\s\S]*?)^\}").expect("pattern")
});
static FIELD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*([A-Za-z0-9_]+)\s+([A-Za-z0-9_]+)(\?|\[\])?((?:[^A-Za-z0-9_\n\r\u{2028}\u{2029}][^\n\r\u{2028}\u{2029}]*)?)$").expect("pattern")
});
static PROVIDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"provider\s*=\s*"([^"]+)""#).expect("pattern"));
static NATIVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"@db\.([A-Za-z0-9_]+)").expect("pattern"));

static UNIQUE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*@@(?:id|unique)\s*\((?:[^\[\]\n]*(?-u:\b)fields\s*:)?\s*\[([^\]]*)\][^\n\r\u{2028}\u{2029}]*$")
        .expect("pattern")
});
/// A key that holds for the rows of a condition only.
static PARTIAL_KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)where\s*:").expect("pattern"));
static PARTIAL_FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"@unique\([^)]*(?-u:\b)where\s*:").expect("pattern"));
static RELATION_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"@relation\s*\((?:[^)]*(?-u:\b)name\s*:)?\s*"([^"]*)""#).expect("pattern"));
static RELATION_FIELDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u:\b)fields\s*:\s*\[([^\]]*)\]").expect("pattern"));
static FIELD_OPTIONS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^)]*\)").expect("pattern"));

/// The name of a relation, and the fields of this model that point to the other one.
pub struct PrismaRelation {
    pub name: Option<String>,
    pub fields: Vec<String>,
}

pub struct PrismaField {
    pub kind: String,
    pub optional: bool,
    pub list: bool,
    pub id: bool,
    pub unique: bool,
    pub native: Option<String>,
    pub relation: PrismaRelation,
}

pub struct PrismaSchema {
    pub provider: Option<String>,
    pub models: HashMap<String, HashMap<String, PrismaField>>,
    pub unique_keys: HashMap<String, Vec<Vec<String>>>,
    pub enums: HashSet<String>,
}

fn strip_comment(line: &str) -> &str {
    match line.find("//") {
        Some(index) if line[..index].matches('"').count().is_multiple_of(2) => &line[..index],
        _ => line,
    }
}

fn is_word(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// `/(?<!@)@name\b/`: the attribute, not the block attribute `@@name`.
fn has_attribute(attributes: &str, name: &str) -> bool {
    let wanted = format!("@{name}");
    attributes.match_indices(&wanted).any(|(at, _)| {
        let after = attributes[at + wanted.len()..].chars().next();
        !attributes[..at].ends_with('@') && after.is_none_or(|after| !is_word(after))
    })
}

fn field_names(list: &str) -> Vec<String> {
    FIELD_OPTIONS
        .replace_all(list, "")
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .collect()
}

fn relation_of(attributes: &str) -> PrismaRelation {
    let fields = RELATION_FIELDS
        .captures(attributes)
        .map(|fields| field_names(&fields[1]));
    PrismaRelation {
        name: RELATION_NAME.captures(attributes).map(|name| name[1].to_string()),
        fields: fields.unwrap_or_default(),
    }
}

fn field_of(line: &str) -> Option<(String, PrismaField)> {
    let found = FIELD.captures(line)?;
    if line.trim_start().starts_with("@@") {
        return None;
    }
    let suffix = found.get(3).map_or("", |part| part.as_str());
    let attributes = found.get(4).map_or("", |part| part.as_str());
    let field = PrismaField {
        kind: found[2].to_string(),
        optional: suffix == "?",
        list: suffix == "[]",
        id: has_attribute(attributes, "id"),
        unique: has_attribute(attributes, "unique") && !PARTIAL_FIELD.is_match(attributes),
        native: NATIVE.captures(attributes).map(|native| native[1].to_string()),
        relation: relation_of(attributes),
    };
    Some((found[1].to_string(), field))
}

/// `schemaIn`.
pub fn parse_schema(file: &Path) -> Option<PrismaSchema> {
    let read = std::fs::read(file).ok()?;
    let text: Vec<&str> = std::str::from_utf8(&read)
        .ok()?
        .split('\n')
        .map(strip_comment)
        .collect();
    let text = text.join("\n");
    let mut schema = PrismaSchema {
        provider: None,
        models: HashMap::new(),
        unique_keys: HashMap::new(),
        enums: HashSet::new(),
    };
    for block in BLOCK.captures_iter(&text) {
        let (kind, name, body) = (&block[1], block[2].to_string(), &block[3]);
        match kind {
            "enum" => {
                schema.enums.insert(name);
            }
            "datasource" => schema.provider = PROVIDER.captures(body).map(|provider| provider[1].to_string()),
            _ => {
                let keys = UNIQUE_KEY
                    .captures_iter(body)
                    .filter(|key| !PARTIAL_KEY.is_match(&key[0]));
                schema
                    .unique_keys
                    .insert(name.clone(), keys.map(|key| field_names(&key[1])).collect());
                schema
                    .models
                    .insert(name, body.split('\n').filter_map(field_of).collect());
            }
        }
    }
    Some(schema)
}

/// `prismaSchema`: the `schema.prisma` in the folder of the client's declaration file.
pub fn prisma_schema(declaration_file: &str) -> Option<PrismaSchema> {
    parse_schema(&Path::new(declaration_file).with_file_name("schema.prisma"))
}

/// `isScalarField`.
pub fn is_scalar_field(schema: &PrismaSchema, field: &PrismaField) -> bool {
    !field.list && (SCALARS.contains(&field.kind.as_str()) || schema.enums.contains(&field.kind))
}

/// `prismaKey`.
pub fn prisma_key(schema: &PrismaSchema, model: &str, property: &str) -> Option<KeyColumn> {
    let field = schema.models.get(model)?.get(property)?;
    let scalar = match field.kind.as_str() {
        "String" => Scalar::String,
        "Int" => Scalar::Number,
        _ => return None,
    };
    if field.optional || field.list {
        return None;
    }
    let natives: &[&str] = if scalar == Scalar::String {
        &TEXT_NATIVES
    } else {
        &NUMBER_NATIVES
    };
    let comparable = field.native.as_deref().is_none_or(|native| natives.contains(&native))
        && schema.provider.as_deref().is_some_and(|provider| {
            EXACT_PROVIDERS.contains(&provider)
                && !(scalar == Scalar::String && CASE_FOLDING_PROVIDERS.contains(&provider))
        });
    Some(KeyColumn {
        primary: field.id,
        unique: field.unique,
        scalar,
        comparable,
    })
}
