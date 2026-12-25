mod compare;
mod resolve;
mod schema;
mod written;

use super::facts::Stated;
use crate::engine::finding::Finding;
use std::collections::{BTreeMap, BTreeSet};

pub use resolve::{exact_optional, module_path};

pub const RULE: &str = "restated-schema";

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Ty {
    Word(&'static str),
    Literal(String),
    Typeof(String),
    Named(String),
    Elements(String),
    Inferred(String),
    Array(Box<Ty>),
    Record(Box<Ty>),
    Union(Vec<Ty>),
    Object(Vec<Field>),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Field {
    pub name: String,
    pub optional: bool,
    pub ty: Ty,
}

#[derive(Clone, Debug)]
pub struct Declared {
    pub name: String,
    pub fields: Vec<Field>,
    pub line: usize,
    pub column: usize,
    pub exported: bool,
}

#[derive(Clone, Debug)]
pub struct Imported {
    pub local: String,
    pub module: String,
    pub name: String,
}

#[derive(Default, Debug)]
pub struct Shapes {
    pub schemas: Vec<Declared>,
    pub types: Vec<Declared>,
    pub aliases: Vec<(String, Ty)>,
    pub locals: Vec<String>,
    pub imports: Vec<Imported>,
    pub required: Vec<String>,
    pub checked: Vec<String>,
    pub module: bool,
    pub exact: bool,
}

pub fn read(file: &crate::typescript::ParsedFile, place: &dyn Fn(u32) -> (usize, usize), shapes: &mut Shapes) {
    written::read(file, place, shapes);
    schema::read(file, place, shapes);
}

fn stem(name: &str) -> String {
    let mut rest = name;
    let mut letters = name.chars();
    if matches!(letters.next(), Some('Z' | 'T' | 'I')) && letters.next().is_some_and(char::is_uppercase) {
        rest = &name[1..];
    }
    let lower = rest.to_lowercase();
    let cut = ["zodschema", "schema", "validator", "type"]
        .iter()
        .find_map(|suffix| lower.strip_suffix(suffix));
    cut.unwrap_or(&lower).to_string()
}

#[derive(Default)]
struct Package<'s> {
    checked: BTreeSet<&'s str>,
    schemas: BTreeMap<String, Vec<(&'s Stated, &'s Declared)>>,
}

fn packages(files: &[Stated]) -> BTreeMap<&str, Package<'_>> {
    let mut packages: BTreeMap<&str, Package> = BTreeMap::new();
    for stated in files {
        let package = packages.entry(stated.package.as_str()).or_default();
        package.checked.extend(stated.shapes.checked.iter().map(String::as_str));
        for schema in &stated.shapes.schemas {
            package
                .schemas
                .entry(stem(&schema.name))
                .or_default()
                .push((stated, schema));
        }
    }
    packages
}

fn replaceable(stated: &Stated, written: &Declared) -> bool {
    let shapes = &stated.shapes;
    shapes.module
        && !stated.file.ends_with(".d.ts")
        && written.fields.len() >= 2
        && shapes.locals.iter().filter(|name| **name == written.name).count() == 1
        && !shapes
            .imports
            .iter()
            .any(|import| matches!(import.local.as_str(), "Array" | "Record"))
}

pub fn findings(files: &[Stated]) -> Vec<Finding> {
    let (index, packages) = (resolve::Index::new(files), packages(files));
    let mut found = Vec::new();
    for stated in files {
        let package = &packages[stated.package.as_str()];
        for written in stated
            .shapes
            .types
            .iter()
            .filter(|written| replaceable(stated, written))
        {
            let stem = stem(&written.name);
            if stem.is_empty() || package.checked.contains(written.name.as_str()) {
                continue;
            }
            let held = package.schemas.get(&stem).map_or(&[][..], Vec::as_slice);
            let matching = held.iter().find(|(owner, schema)| {
                (schema.exported || owner.file == stated.file)
                    && compare::Sides {
                        index: &index,
                        exact: stated.shapes.exact,
                    }
                    .fields(
                        &index.fields(&schema.fields, owner),
                        &index.fields(&written.fields, stated),
                    )
            });
            let Some((owner, schema)) = matching else { continue };
            let message = format!(
                "`{}` writes out the fields of schema `{}` ({}:{}). Declare it as `z.infer<typeof {}>` so a new \
                 field reaches both.",
                written.name, schema.name, owner.file, schema.line, schema.name
            );
            let at = (written.line, written.column);
            found.push(super::finding(&stated.file, at, RULE, written.name.clone(), message));
        }
    }
    found
}
