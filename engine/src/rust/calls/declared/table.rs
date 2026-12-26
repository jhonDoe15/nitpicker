use super::super::sites::Found;
use super::Items;
use crate::context::calls::{Facts, Function};
use std::collections::{HashMap, HashSet};

const LONGEST_CHAIN: usize = 8;

pub struct Declared {
    pub path: Option<String>,
    pub root: Option<String>,
    pub name: String,
    pub function: Function,
}

#[derive(Default)]
pub struct Table {
    pub list: Vec<Declared>,
    paths: HashMap<String, Vec<usize>>,
    named: HashMap<String, Vec<usize>>,
    pub names: HashSet<String>,
    pub constants: HashMap<String, String>,
    pub variants: HashSet<String>,
    reexports: HashMap<String, Vec<String>>,
    aliases: HashMap<String, Vec<String>>,
}

impl Table {
    pub fn at(&self, path: &str, root: Option<&str>) -> Vec<usize> {
        let mut paths = vec![path];
        for _ in 0..LONGEST_CHAIN {
            let found: Vec<usize> = paths
                .iter()
                .filter_map(|path| self.paths.get(*path))
                .flatten()
                .copied()
                .collect();
            if !found.is_empty() {
                let of = |wanted: Option<&str>| {
                    let same = found.iter().filter(|at| self.list[**at].root.as_deref() == wanted);
                    same.copied().collect::<Vec<_>>()
                };
                let near = of(root);
                return if near.is_empty() { of(None) } else { near };
            }
            paths = paths
                .iter()
                .filter_map(|path| self.reexports.get(*path))
                .flatten()
                .map(String::as_str)
                .collect();
        }
        Vec::new()
    }

    pub fn named(&self, name: &str) -> Vec<usize> {
        let mut names = vec![name];
        let mut at = 0;
        while at < names.len() && names.len() <= LONGEST_CHAIN {
            for original in self.aliases.get(names[at]).into_iter().flatten() {
                if !names.contains(&original.as_str()) {
                    names.push(original);
                }
            }
            at += 1;
        }
        names
            .into_iter()
            .filter_map(|name| self.named.get(name))
            .flatten()
            .copied()
            .collect()
    }

    fn doubled(&mut self) {
        let mut same: HashMap<(&str, Option<&str>), Vec<usize>> = HashMap::new();
        for (at, declared) in self.list.iter().enumerate() {
            if let Some(path) = &declared.path {
                same.entry((path, declared.root.as_deref())).or_default().push(at);
            }
        }
        let mut doubled: Vec<usize> = same.into_values().filter(|same| same.len() > 1).flatten().collect();
        for targets in self.reexports.values().filter(|targets| targets.len() > 1) {
            doubled.extend(targets.iter().filter_map(|target| self.paths.get(target)).flatten());
        }
        for at in doubled {
            refuse_as_doubled(&mut self.list[at]);
        }
    }

    fn alias(&mut self, mut aliases: Vec<(String, String)>) {
        while let Some(at) = aliases.iter().position(|(original, _)| self.names.contains(original)) {
            let (original, alias) = aliases.swap_remove(at);
            self.names.insert(alias.clone());
            self.aliases.entry(alias).or_default().push(original);
        }
    }
}

fn refuse_as_doubled(declared: &mut Declared) {
    declared
        .function
        .incomplete
        .get_or_insert_with(|| "declared more than once".to_string());
}

/// What the files say about the table's names before the whole project is known.
#[derive(Default)]
struct Joined {
    nested: HashSet<String>,
    aliases: Vec<(String, String)>,
    /// How many types share a name.
    types: HashMap<String, usize>,
    /// The value of each constant, none when two files give it different ones.
    constants: HashMap<String, Option<String>>,
}

impl Joined {
    fn add(&mut self, items: Items, table: &mut Table) {
        table.list.extend(items.functions);
        for (path, value) in items.constants {
            let same = self.constants.get(&path).is_none_or(|known| *known == value);
            self.constants.insert(path, value.filter(|_| same));
        }
        table.variants.extend(items.variants);
        self.nested.extend(items.nested);
        for (name, target) in items.reexports {
            let targets = table.reexports.entry(name).or_default();
            if !targets.contains(&target) {
                targets.push(target);
            }
        }
        self.aliases.extend(items.aliases);
        for name in items.types {
            *self.types.entry(name).or_insert(0) += 1;
        }
    }
}

pub fn table(found: Vec<Items>) -> Table {
    let mut table = Table::default();
    let mut joined = Joined::default();
    for items in found {
        joined.add(items, &mut table);
    }
    let constants = joined.constants.into_iter();
    table.constants = constants.filter_map(|(path, value)| Some((path, value?))).collect();
    for (at, declared) in table.list.iter_mut().enumerate() {
        if let Some(path) = &declared.path {
            table.paths.entry(path.clone()).or_default().push(at);
        }
        table.named.entry(declared.name.clone()).or_default().push(at);
        table.names.insert(declared.name.clone());
        if let Some(kind) = &mut declared.function.return_type {
            let path = kind.text.split('<').next().unwrap_or_default();
            let bare = path.rsplit("::").next().unwrap_or_default();
            kind.shared = joined.types.get(bare).is_some_and(|times| *times > 1);
        }
    }
    table.doubled();
    let nested = |declared: &&mut Declared| joined.nested.contains(&declared.name);
    for declared in table.list.iter_mut().filter(nested) {
        refuse_as_doubled(declared);
    }
    table.alias(joined.aliases);
    table
}

pub fn link(table: Table, found: Vec<Found>, mentioned: &HashMap<String, &'static str>) -> Facts {
    let mut list = table.list;
    let mut library = Vec::new();
    let mut refused: Vec<Option<&'static str>> = vec![None; list.len()];
    for one in found {
        library.extend(one.library);
        for (at, call) in one.calls {
            list[at].function.calls.push(call);
        }
        for (at, reason) in one.refused {
            refused[at] = Some(refused[at].map_or(reason, |known| known.min(reason)));
        }
    }
    let functions = list
        .into_iter()
        .enumerate()
        .map(|(at, declared)| {
            let mut function = declared.function;
            let other = mentioned.get(&declared.name).copied().or(refused[at]);
            function.incomplete = function.incomplete.or_else(|| other.map(String::from));
            let tests_only = !function.calls.is_empty() && function.calls.iter().all(|call| call.test);
            if function.incomplete.is_none() && tests_only {
                function.incomplete = Some("only tests call it".to_string());
            }
            function
        })
        .collect();
    Facts { functions, library }
}
