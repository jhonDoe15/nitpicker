//! Whether a switch is over a set: follows the declared type of the switched value to where the set is declared.
use super::model::{ClosedSet, Field, Import, Names, Over, Read, Switch, is_java, last};
use crate::typescript::resolve::Modules;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MAX_BARRELS: usize = 6;

pub struct Project<'r> {
    root: &'r Path,
    read: &'r Read,
    fields: HashMap<&'r str, Vec<&'r Field>>,
    /// The files that declare a type, by its last name.
    types: HashMap<&'r str, Vec<&'r str>>,
}

/// `status` for `getStatus`.
fn field(getter: &str) -> Option<String> {
    let mut letters = getter.strip_prefix("get")?.chars();
    let first = letters.next().filter(|first| first.is_uppercase())?;
    Some(first.to_lowercase().collect::<String>() + letters.as_str())
}

/// The name in the `package.json` nearest above the file.
fn package_name(root: &Path, file: &str) -> Option<String> {
    let found = Path::new(file)
        .ancestors()
        .skip(1)
        .find_map(|folder| crate::engine::source::read_text(&root.join(folder).join("package.json")))?;
    let manifest: serde_json::Value = serde_json::from_str(&found).ok()?;
    Some(manifest["name"].as_str()?.to_string())
}

impl<'r> Project<'r> {
    pub fn of(root: &'r Path, read: &'r Read) -> Project<'r> {
        let mut project = Project {
            root,
            read,
            fields: HashMap::new(),
            types: HashMap::new(),
        };
        for field in &read.fields {
            project.fields.entry(&field.name).or_default().push(field);
        }
        for (file, names) in &read.names {
            for name in &names.types {
                project.types.entry(last(name)).or_default().push(file);
            }
        }
        project
    }

    fn followed(&self, source: &str, file: &str) -> Option<String> {
        let found = Modules::shared().followed(source, &self.root.join(file))?;
        Some(found.strip_prefix(self.root).ok()?.to_string_lossy().replace('\\', "/"))
    }

    /// The import of `name` leads to the declared file and type, directly, through barrels, or by the name of its
    /// workspace package.
    fn leads(&self, file: &str, import: &Import, wanted: ((&str, &str), &str), depth: usize) -> bool {
        let (declared, name) = wanted;
        match self.followed(&import.source, file) {
            Some(found) => self.gives(&found, name, declared, depth),
            None if import.source.starts_with('.') => false,
            None => package_name(self.root, declared.0).is_some_and(|package| {
                let rest = import.source.strip_prefix(package.as_str());
                name == declared.1 && rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            }),
        }
    }

    /// The module hands out `name`, and it is the declared type.
    fn gives(&self, module: &str, name: &str, declared: (&str, &str), depth: usize) -> bool {
        let (target, set) = declared;
        let Some(names) = self.read.names.get(module).filter(|_| depth < MAX_BARRELS) else {
            return false;
        };
        if names.types.contains(name) {
            return module == target && name == set;
        }
        if let Some(import) = names.passed_on.get(name).or_else(|| names.imports.get(name)) {
            return self.leads(module, import, (declared, &import.name), depth + 1);
        }
        names.wildcards.iter().any(|source| {
            let import = Import {
                source: source.clone(),
                name: name.to_string(),
            };
            self.leads(module, &import, (declared, name), depth + 1)
        })
    }

    /// The type, as written in the file, is the one with this name that `target` declares.
    fn is_type(&self, file: &str, written: &str, target: &str, name: &str) -> bool {
        let Some(names) = self.read.names.get(file) else {
            return false;
        };
        if is_java(file) {
            return self.is_class(file, names, written, target, name);
        }
        let (first, rest) = written
            .split_once('.')
            .map_or((written, None), |(first, rest)| (first, Some(rest)));
        if names.types.contains(first) {
            return file == target && written == name;
        }
        match (names.imports.get(first), rest) {
            (Some(import), Some(rest)) => {
                import.name == "*" && rest == name && self.leads(file, import, ((target, name), name), 0)
            }
            (Some(import), None) => self.leads(file, import, ((target, name), &import.name), 0),
            _ => false,
        }
    }

    fn is_class(&self, file: &str, names: &Names, written: &str, target: &str, name: &str) -> bool {
        if last(written) != last(name) {
            return false;
        }
        if names.types.iter().any(|own| last(own) == last(written)) {
            return file == target;
        }
        let Some(there) = self.read.names.get(target) else {
            return false;
        };
        let full = format!("{}.{name}", there.package);
        let first = written.split('.').next().unwrap_or(written);
        if let Some(import) = names.imports.get(first) {
            return import.source == full || full.starts_with(&format!("{}.", import.source));
        }
        if written.contains('.') && full.ends_with(&format!(".{written}")) && written.starts_with(char::is_lowercase) {
            return true;
        }
        let holder = full.strip_suffix(&format!(".{written}"));
        holder.is_some_and(|holder| names.package == holder || names.wildcards.iter().any(|package| package == holder))
    }

    /// The project's files that declare the type that is written here.
    fn declaring(&self, file: &str, written: &str) -> Vec<&'r str> {
        let known = self.types.get(last(written)).into_iter().flatten().copied();
        let is_it = |target: &&str| {
            let names = self.read.names.get(*target).into_iter().flat_map(|names| &names.types);
            let mut same = names.filter(|name| last(name) == last(written));
            is_java(target) == is_java(file) && same.any(|name| self.is_type(file, written, target, name))
        };
        known.filter(is_it).collect()
    }

    fn is_member(&self, file: &str, owner: Option<&str>, name: &str, set: &ClosedSet) -> bool {
        let same = |each: &&&Field| is_java(&each.file) == is_java(file);
        let named = |name: &str| -> Vec<&Field> {
            self.fields
                .get(name)
                .into_iter()
                .flatten()
                .filter(same)
                .copied()
                .collect()
        };
        let mut all = named(name);
        if is_java(file) {
            all.extend(field(name).into_iter().flat_map(|field| named(&field)));
        }
        if let Some(owner) = owner {
            let declaring = self.declaring(file, owner);
            if declaring.is_empty() {
                return false;
            }
            let own: Vec<&Field> = all
                .iter()
                .copied()
                .filter(|each| last(&each.owner) == last(owner) && declaring.contains(&each.file.as_str()))
                .collect();
            if !own.is_empty() {
                all = own;
            }
        }
        let is_set = |each: &&Field| match &each.over {
            Over::Type(written) => self.is_type(&each.file, written, &set.file, &set.name),
            _ => false,
        };
        !all.is_empty() && all.iter().all(is_set)
    }

    pub fn is_over(&self, switch: &Switch, set: &ClosedSet) -> bool {
        if let Some(tag) = &set.tag {
            return match &switch.over {
                Over::Member {
                    owner: Some(owner),
                    name,
                } => name == tag && self.is_type(&switch.file, owner, &set.file, &set.name),
                _ => false,
            };
        }
        if let Some(owner) = &switch.owner {
            return set.qualified && self.is_type(&switch.file, owner, &set.file, &set.name);
        }
        match &switch.over {
            _ if set.qualified => false,
            Over::Type(written) => self.is_type(&switch.file, written, &set.file, &set.name),
            Over::Member { owner, name } => self.is_member(&switch.file, owner.as_deref(), name, set),
            _ => false,
        }
    }
}

pub fn absolute(root: &str) -> PathBuf {
    let root = std::path::absolute(root).unwrap_or_else(|_| root.into());
    root.canonicalize().unwrap_or(root)
}
