mod schema;
mod written;

use super::facts::Stated;
use crate::engine::finding::Finding;
use std::collections::{BTreeMap, BTreeSet};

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
}

#[derive(Default, Debug)]
pub struct Shapes {
    pub schemas: Vec<Declared>,
    pub types: Vec<Declared>,
    pub aliases: Vec<(String, Ty)>,
    pub names: Vec<String>,
    pub checked: Vec<String>,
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
    let cut = ["zodschema", "schema", "validator", "type"].iter().find_map(|suffix| lower.strip_suffix(suffix));
    cut.unwrap_or(&lower).to_string()
}

#[derive(Default)]
struct Names<'s> {
    aliases: BTreeMap<&'s str, &'s Ty>,
    declared: BTreeMap<&'s str, usize>,
}

#[derive(Default)]
struct Package<'s> {
    checked: BTreeSet<&'s str>,
    schemas: BTreeMap<String, Vec<(&'s str, &'s Declared)>>,
}

impl Names<'_> {
    fn sole(&self, name: &str) -> bool {
        self.declared.get(name).is_none_or(|count| *count == 1)
    }

    fn members(&self, ty: &Ty, depth: usize, out: &mut Vec<Ty>) {
        match ty {
            Ty::Union(members) => members.iter().for_each(|member| self.members(member, depth, out)),
            Ty::Named(name) if depth < 4 && self.sole(name) => match self.aliases.get(name.as_str()) {
                Some(alias @ (Ty::Union(_) | Ty::Elements(_) | Ty::Literal(_) | Ty::Word(_))) => {
                    self.members(alias, depth + 1, out);
                }
                _ => out.push(ty.clone()),
            },
            _ => out.push(ty.clone()),
        }
    }

    fn same(&self, inferred: &Ty, written: &Ty) -> bool {
        let (mut left, mut right) = (Vec::new(), Vec::new());
        self.members(inferred, 0, &mut left);
        self.members(written, 0, &mut right);
        left.iter().all(|one| right.iter().any(|other| self.member(one, other)))
            && right.iter().all(|other| left.iter().any(|one| self.member(one, other)))
    }

    fn member(&self, inferred: &Ty, written: &Ty) -> bool {
        match (inferred, written) {
            (Ty::Inferred(schema), Ty::Named(name)) => {
                self.sole(schema)
                    && self.sole(name)
                    && matches!(self.aliases.get(name.as_str()), Some(Ty::Inferred(of)) if of == schema)
            }
            (Ty::Elements(values), Ty::Named(name)) => values == name && self.sole(name),
            (Ty::Array(one), Ty::Array(other)) | (Ty::Record(one), Ty::Record(other)) => self.same(one, other),
            (Ty::Object(one), Ty::Object(other)) => self.fields(one, other),
            (Ty::Inferred(name) | Ty::Elements(name) | Ty::Typeof(name), _) => inferred == written && self.sole(name),
            _ => inferred == written,
        }
    }

    fn fields(&self, inferred: &[Field], written: &[Field]) -> bool {
        inferred.len() == written.len()
            && inferred.iter().all(|field| {
                written.iter().any(|other| {
                    other.name == field.name && other.optional == field.optional && self.same(&field.ty, &other.ty)
                })
            })
    }
}

fn names(files: &[Stated]) -> Names<'_> {
    let mut names = Names::default();
    for stated in files {
        for (name, ty) in &stated.shapes.aliases {
            names.aliases.insert(name, ty);
        }
        for name in &stated.shapes.names {
            *names.declared.entry(name).or_default() += 1;
        }
    }
    names
}

fn packages(files: &[Stated]) -> BTreeMap<&str, Package<'_>> {
    let mut packages: BTreeMap<&str, Package> = BTreeMap::new();
    for stated in files {
        let package = packages.entry(stated.package.as_str()).or_default();
        package.checked.extend(stated.shapes.checked.iter().map(String::as_str));
        for schema in &stated.shapes.schemas {
            let held = package.schemas.entry(stem(&schema.name)).or_default();
            held.push((&stated.file, schema));
        }
    }
    packages
}

pub fn findings(files: &[Stated]) -> Vec<Finding> {
    let (names, packages) = (names(files), packages(files));
    let mut found = Vec::new();
    for stated in files {
        let package = &packages[stated.package.as_str()];
        for written in &stated.shapes.types {
            let stem = stem(&written.name);
            if stem.is_empty() || written.fields.len() < 2 || package.checked.contains(written.name.as_str()) {
                continue;
            }
            let held = package.schemas.get(&stem).map_or(&[][..], Vec::as_slice);
            let Some((file, schema)) = held.iter().find(|(_, one)| names.fields(&one.fields, &written.fields)) else {
                continue;
            };
            let message = format!(
                "`{}` writes out the fields of schema `{}` ({}:{}). Declare it as `z.infer<typeof {}>` so a new \
                 field reaches both.",
                written.name, schema.name, file, schema.line, schema.name
            );
            let at = (written.line, written.column);
            found.push(super::finding(&stated.file, at, RULE, written.name.clone(), message));
        }
    }
    found
}
