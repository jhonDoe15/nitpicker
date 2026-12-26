use super::super::facts::Stated;
use super::{Field, Ty};
use std::collections::BTreeMap;
use std::path::Path;

const DEPTH: usize = 6;

fn module_of(file: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    stem.strip_suffix("/index").unwrap_or(stem).to_string()
}

pub fn module_path(from: &str, specifier: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            name => parts.push(name),
        }
    }
    let joined = parts.join("/");
    let stem = ["js", "mjs", "cjs", "ts", "mts", "cts", "jsx", "tsx"]
        .iter()
        .find_map(|extension| joined.strip_suffix(&format!(".{extension}")))
        .unwrap_or(&joined);
    Some(stem.strip_suffix("/index").unwrap_or(stem).to_string())
}

fn origin(file: &Stated, name: &str) -> (String, String) {
    if let Some(import) = file.shapes.imports.iter().find(|import| import.local == name) {
        let module = if import.module.starts_with('.') {
            module_path(&file.file, &import.module)
        } else {
            None
        };
        return (module.unwrap_or_else(|| import.module.clone()), import.name.clone());
    }
    let local = file.shapes.locals.iter().any(|held| held == name);
    (
        if local { module_of(&file.file) } else { String::new() },
        name.to_string(),
    )
}

fn qualified(ty: &Ty, file: &Stated, through: Option<&str>) -> Ty {
    let key = |name: &str| {
        let (mut module, name) = origin(file, name);
        if let Some(through) = through.filter(|_| module == module_of(&file.file)) {
            module = through.to_string();
        }
        format!("{module}#{name}")
    };
    let inside = |ty: &Ty| Box::new(qualified(ty, file, through));
    match ty {
        Ty::Named(name) if name == "Date" && origin(file, name).0.is_empty() => Ty::Word("Date"),
        Ty::Named(name) => Ty::Named(key(name)),
        Ty::Typeof(name) => Ty::Typeof(key(name)),
        Ty::Elements(name) => Ty::Elements(key(name)),
        Ty::Inferred(name) => Ty::Inferred(key(name)),
        Ty::Array(item) => Ty::Array(inside(item)),
        Ty::Record(value) => Ty::Record(inside(value)),
        Ty::Union(members) => Ty::Union(members.iter().map(|member| qualified(member, file, through)).collect()),
        Ty::Object(fields) => Ty::Object(
            fields
                .iter()
                .map(|field| Field {
                    ty: qualified(&field.ty, file, through),
                    ..field.clone()
                })
                .collect(),
        ),
        Ty::Word(_) | Ty::Literal(_) => ty.clone(),
    }
}

fn exported_as(file: &str, specifier: &str) -> bool {
    let scope = if specifier.starts_with('@') { 2 } else { 1 };
    let subpath: Vec<&str> = specifier.split('/').skip(scope).collect();
    !subpath.is_empty() && format!("/{file}").ends_with(&format!("/{}", subpath.join("/")))
}

pub struct Index<'s> {
    modules: BTreeMap<String, &'s Stated>,
    declaring: BTreeMap<&'s str, Vec<&'s Stated>>,
}

impl<'s> Index<'s> {
    pub fn new(files: &'s [Stated]) -> Index<'s> {
        let mut index = Index {
            modules: BTreeMap::new(),
            declaring: BTreeMap::new(),
        };
        for stated in files {
            index.modules.insert(module_of(&stated.file), stated);
            for name in &stated.shapes.locals {
                index.declaring.entry(name).or_default().push(stated);
            }
        }
        index
    }

    pub fn fields(&self, fields: &[Field], file: &Stated) -> Vec<Field> {
        fields
            .iter()
            .map(|field| Field {
                ty: qualified(&field.ty, file, None),
                ..field.clone()
            })
            .collect()
    }

    fn declared<'k>(&self, key: &'k str) -> Option<(&'s Stated, &'k str, Option<&'k str>)> {
        let (module, name) = key.rsplit_once('#')?;
        if let Some(file) = self.modules.get(module) {
            let once = file.shapes.locals.iter().filter(|held| *held == name).count() == 1;
            return once.then_some((*file, name, None));
        }
        match self.declaring.get(name).map(Vec::as_slice) {
            Some([file]) if exported_as(&module_of(&file.file), module) => Some((*file, name, Some(module))),
            _ => None,
        }
    }

    pub fn alias(&self, key: &str) -> Option<Ty> {
        let (file, name, through) = self.declared(key)?;
        let (_, ty) = file.shapes.aliases.iter().find(|(held, _)| held == name)?;
        Some(qualified(ty, file, through))
    }

    pub fn required(&self, key: &str) -> bool {
        self.declared(key)
            .is_some_and(|(file, name, _)| file.shapes.required.iter().any(|held| held == name))
    }
}

fn exact(config: &Path, depth: usize) -> bool {
    let Some(text) = crate::engine::source::read_text(config) else {
        return false;
    };
    let compact: String = text.chars().filter(|character| !character.is_whitespace()).collect();
    if compact.contains("\"exactOptionalPropertyTypes\":true") {
        return true;
    }
    let Some((_, after)) = compact.split_once("\"extends\":") else {
        return false;
    };
    let listed = match after.strip_prefix('[') {
        Some(list) => list.split(']').next().unwrap_or_default(),
        None => after.split([',', '}']).next().unwrap_or_default(),
    };
    listed
        .split('"')
        .filter(|part| !part.is_empty() && *part != ",")
        .any(|base| {
            if base.contains("strictest") {
                return true;
            }
            let name = if base.ends_with(".json") {
                base.to_string()
            } else {
                format!("{base}.json")
            };
            depth < DEPTH && base.starts_with('.') && config.parent().is_some_and(|at| exact(&at.join(name), depth + 1))
        })
}

pub fn exact_optional(project: &Path, file: &str) -> bool {
    let mut folder = Path::new(file).parent();
    while let Some(at) = folder {
        let entries = std::fs::read_dir(project.join(at)).into_iter().flatten().flatten();
        let mut configs = entries.map(|entry| entry.path()).filter(|path| {
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
            name.starts_with("tsconfig") && name.ends_with(".json")
        });
        if configs.any(|config| exact(&config, 0)) {
            return true;
        }
        folder = at.parent();
    }
    false
}
