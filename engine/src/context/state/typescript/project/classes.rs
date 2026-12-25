use super::summary::{Class, Summary};
use std::collections::{HashMap, HashSet};

const ENDINGS: &[&str] = &["", ".ts", ".tsx", ".mts", ".cts", "/index.ts", "/index.tsx"];
const COMPILED: &[&str] = &[".js", ".jsx", ".mjs", ".cjs"];

pub struct Classes {
    pub list: Vec<Class>,
    pub holders: HashMap<String, Vec<usize>>,
    files: Vec<String>,
    by_path: HashMap<String, usize>,
    imports: Vec<HashMap<String, (String, String)>>,
    exports: Vec<HashMap<String, String>>,
    local: HashMap<(usize, String), Option<usize>>,
}

pub enum Chain {
    Holds,
    Misses,
    Unknown,
}

fn joined(from: &str, specifier: &str) -> Option<String> {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

impl Classes {
    pub fn new(files: Vec<String>, summaries: Vec<Summary>) -> Classes {
        let by_path = files.iter().enumerate().map(|(at, file)| (file.clone(), at)).collect();
        let (mut list, mut imports, mut exports, mut local) = (Vec::new(), Vec::new(), Vec::new(), HashMap::new());
        for (at, summary) in summaries.into_iter().enumerate() {
            for class in summary.classes {
                let id = list.len();
                if !class.name.is_empty() {
                    local
                        .entry((at, class.name.clone()))
                        .and_modify(|found| *found = None)
                        .or_insert(Some(id));
                }
                list.push(class);
            }
            imports.push(summary.imports);
            exports.push(summary.exports);
        }
        let mut holders: HashMap<String, Vec<usize>> = HashMap::new();
        for (id, class) in list.iter().enumerate() {
            class
                .fields
                .iter()
                .for_each(|field| holders.entry(field.clone()).or_default().push(id));
        }
        Classes {
            list,
            holders,
            files,
            by_path,
            imports,
            exports,
            local,
        }
    }

    fn module(&self, from: usize, specifier: &str) -> Option<usize> {
        if !specifier.starts_with('.') {
            return None;
        }
        let path = joined(&self.files[from], specifier)?;
        let stem = COMPILED.iter().find_map(|ending| path.strip_suffix(ending));
        let found = |base: &str| {
            ENDINGS
                .iter()
                .find_map(|ending| self.by_path.get(&format!("{base}{ending}")))
        };
        found(&path).or_else(|| stem.and_then(found)).copied()
    }

    pub fn named(&self, file: usize, name: &str) -> Option<usize> {
        if let Some(local) = self.local.get(&(file, name.to_string())) {
            return local.filter(|_| !self.imports[file].contains_key(name));
        }
        let (specifier, imported) = self.imports[file].get(name)?;
        let target = self.module(file, specifier)?;
        let inner = self.exports[target].get(imported)?;
        self.local.get(&(target, inner.clone())).copied().flatten()
    }

    fn called(&self, name: &str) -> impl Iterator<Item = usize> {
        (0..self.list.len()).filter(move |id| self.list[*id].name == name)
    }

    pub fn candidates(&self, file: usize, name: &str) -> Vec<usize> {
        if let Some(id) = self.named(file, name) {
            return vec![id];
        }
        let imported = self.imports[file].get(name).map(|(_, imported)| imported.as_str());
        let wanted = imported.filter(|it| *it != "default").unwrap_or(name);
        self.called(wanted).collect()
    }

    fn parents(&self, class: usize) -> Vec<usize> {
        match self.list[class].extends.as_deref() {
            None => Vec::new(),
            Some("") => (0..self.list.len()).filter(|id| *id != class).collect(),
            Some(parent) => self.candidates(self.list[class].file, parent),
        }
    }

    pub fn ancestors(&self, class: usize) -> HashSet<usize> {
        let (mut found, mut next) = (HashSet::new(), self.parents(class));
        while let Some(id) = next.pop() {
            if id != class && found.insert(id) {
                next.extend(self.parents(id));
            }
        }
        found
    }

    pub fn inherits(&self, class: usize, wanted: usize) -> Chain {
        let (mut current, mut seen) = (class, HashSet::new());
        loop {
            if current == wanted {
                return Chain::Holds;
            }
            let Some(parent) = &self.list[current].extends else {
                return Chain::Misses;
            };
            match self.named(self.list[current].file, parent) {
                Some(next) if seen.insert(next) => current = next,
                _ => return Chain::Unknown,
            }
        }
    }
}
