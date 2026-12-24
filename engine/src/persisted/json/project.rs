use super::model::{Converter, File, Form, Root, Type};
use super::shape;
use crate::persisted::Source;
use crate::persisted::compare::qualified;
use std::collections::{BTreeMap, HashMap, HashSet};

const LISTS: [&str; 5] = ["List", "Set", "Collection", "ArrayList", "LinkedHashSet"];
const SINGLE: [&str; 20] = [
    "String",
    "boolean",
    "byte",
    "short",
    "int",
    "long",
    "float",
    "double",
    "char",
    "Boolean",
    "Integer",
    "Long",
    "Double",
    "Float",
    "Short",
    "BigDecimal",
    "BigInteger",
    "UUID",
    "Instant",
    "ZonedDateTime",
];

pub struct Project {
    files: Vec<File>,
    types: HashMap<String, Vec<(usize, usize)>>,
}

pub struct Reached<'a> {
    pub path: &'a str,
    pub value: &'a Type,
}

pub struct Stored<'a> {
    pub root: &'a Root,
    pub types: BTreeMap<String, Reached<'a>>,
}

fn words(written: &str) -> impl Iterator<Item = &str> {
    written
        .split(|letter: char| !(letter.is_alphanumeric() || letter == '_' || letter == '.'))
        .filter(|word| word.starts_with(char::is_alphabetic))
}

impl Project {
    pub fn read(sources: &[Source]) -> Project {
        let files: Vec<File> = sources
            .iter()
            .filter(|source| source.path.ends_with(".java"))
            .filter_map(|source| shape::read(&source.path, &source.text))
            .collect();
        let mut types: HashMap<String, Vec<(usize, usize)>> = HashMap::new();
        for (at, file) in files.iter().enumerate() {
            for (one, value) in file.types.iter().enumerate() {
                types
                    .entry(qualified(&file.package, &value.name))
                    .or_default()
                    .push((at, one));
            }
        }
        Project { files, types }
    }

    fn resolve(&self, file: &File, scope: &str, written: &str) -> Option<String> {
        let mut outer = scope;
        loop {
            let name = qualified(&file.package, &format!("{outer}.{written}"));
            if self.types.contains_key(&name) {
                return self.unique(name);
            }
            match outer.rsplit_once('.') {
                Some((next, _)) => outer = next,
                None => break,
            }
        }
        let (first, rest) = written
            .split_once('.')
            .map_or((written, None), |(first, rest)| (first, Some(rest)));
        if let Some(import) = file
            .imports
            .iter()
            .find(|import| import.ends_with(&format!(".{first}")))
        {
            let name = rest.map_or_else(|| import.clone(), |rest| format!("{import}.{rest}"));
            return self.unique(name);
        }
        let mut names = vec![qualified(&file.package, written), written.to_string()];
        if !names.iter().any(|name| self.types.contains_key(name)) {
            names = file
                .imports
                .iter()
                .filter_map(|import| import.strip_suffix(".*"))
                .map(|package| qualified(package, written))
                .collect();
        }
        names.dedup();
        let mut known = names
            .into_iter()
            .filter(|name| self.types.contains_key(name));
        let found = known.next()?;
        known
            .next()
            .is_none()
            .then_some(found)
            .and_then(|name| self.unique(name))
    }

    fn unique(&self, name: String) -> Option<String> {
        (self.types.get(&name)?.len() == 1).then_some(name)
    }

    pub fn form(&self, path: &str, scope: &str, written: &str) -> Option<Form> {
        let bare = written.split('<').next().unwrap_or(written).trim();
        let short = bare.rsplit('.').next().unwrap_or(bare);
        if ["char[]", "byte[]"].contains(&written) {
            return Some(Form::Single);
        }
        if written.ends_with("[]") {
            return Some(Form::List);
        }
        let file = self.files.iter().find(|file| file.path == path)?;
        if let Some(name) = self.resolve(file, scope, bare) {
            let (at, one) = self.types[&name][0];
            let value = &self.files[at].types[one];
            return match (value.enumeration, value.custom) {
                (_, true) => None,
                (true, false) => Some(Form::Single),
                (false, false) => Some(Form::Object),
            };
        }
        if LISTS.contains(&short) {
            return Some(Form::List);
        }
        if ["Map", "HashMap", "LinkedHashMap", "ObjectNode"].contains(&short) {
            return Some(Form::Object);
        }
        SINGLE.contains(&short).then_some(Form::Single)
    }

    fn reach<'a>(&'a self, file: &'a File, root: &'a Root, written: &str) -> Stored<'a> {
        let mut types = BTreeMap::new();
        let mut seen = HashSet::new();
        let mut waiting: Vec<(&File, String, String)> = words(written)
            .map(|word| (file, root.entity.clone(), word.to_string()))
            .collect();
        while let Some((from, scope, word)) = waiting.pop() {
            let Some(name) = self.resolve(from, &scope, &word) else {
                continue;
            };
            if !seen.insert(name.clone()) {
                continue;
            }
            let (at, one) = self.types[&name][0];
            let (owner, value) = (&self.files[at], &self.files[at].types[one]);
            if value.custom || value.enumeration {
                continue;
            }
            for property in &value.properties {
                waiting.extend(
                    words(&property.written)
                        .map(|word| (owner, value.name.clone(), word.to_string())),
                );
            }
            types.insert(
                name,
                Reached {
                    path: &owner.path,
                    value,
                },
            );
        }
        Stored { root, types }
    }

    pub fn stored(&self) -> BTreeMap<(&str, &str, &str), Stored<'_>> {
        let converters: Vec<(&File, &Converter)> = self
            .files
            .iter()
            .flat_map(|file| file.converters.iter().map(move |one| (file, one)))
            .collect();
        let mut found = BTreeMap::new();
        for file in &self.files {
            for root in &file.roots {
                let explicit = root
                    .converter
                    .as_ref()
                    .and_then(|name| converters.iter().find(|(_, one)| &one.name == name));
                let applied = converters
                    .iter()
                    .find(|(_, one)| one.applies && one.value == root.written);
                let converter = explicit.or_else(|| applied.filter(|_| root.converter.is_none()));
                if !root.native && converter.is_none() {
                    continue;
                }
                let key = (
                    file.path.as_str(),
                    root.entity.as_str(),
                    root.field.as_str(),
                );
                found.insert(key, self.reach(file, root, &root.written));
            }
        }
        found
    }
}
