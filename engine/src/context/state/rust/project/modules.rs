use super::Listed;
use crate::context::state::rust::owners;
use crate::engine::source::{ParentTable, parent};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

pub struct Modules {
    children: Vec<Option<Vec<usize>>>,
}

fn joined(folder: &str, relative: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|it| !it.is_empty()).collect();
    for part in relative.split('/') {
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

fn child(listed: &Listed, item: Node, paths: &HashMap<&str, usize>) -> Option<usize> {
    let (folder, last) = listed.name.rsplit_once('/').unwrap_or(("", &listed.name));
    let stem = last.strip_suffix(".rs").unwrap_or(last);
    let inline = std::iter::successors(parent(item), |it| parent(*it)).filter(|it| it.kind() == "mod_item");
    let mut inline: Vec<String> = inline.map(|it| owners::name(&listed.file, it)).collect();
    inline.reverse();
    let mut moved = owners::attributes(&listed.file, item)
        .into_iter()
        .filter(|it| it.starts_with("#[path"));
    if let Some(attribute) = moved.next() {
        let target = joined(folder, attribute.split('"').nth(1)?)?;
        return paths.get(target.as_str()).copied().filter(|_| inline.is_empty());
    }
    let own = Some(stem).filter(|it| !matches!(*it, "mod" | "lib" | "main"));
    let name = owners::name(&listed.file, item);
    let steps: Vec<&str> = own
        .into_iter()
        .chain(inline.iter().map(String::as_str))
        .chain([name.as_str()])
        .collect();
    let path = joined(folder, &steps.join("/"))?;
    let found = paths
        .get(format!("{path}.rs").as_str())
        .or_else(|| paths.get(format!("{path}/mod.rs").as_str()));
    found.copied()
}

impl Modules {
    pub fn of(files: &[Listed]) -> Modules {
        let paths: HashMap<&str, usize> = files
            .iter()
            .enumerate()
            .map(|(at, it)| (it.name.as_str(), at))
            .collect();
        let declared = |listed: &Listed| {
            let root = listed.file.tree.root_node();
            let _parents = ParentTable::of(root);
            let modules = owners::outside_modules(&listed.file, root);
            modules
                .into_iter()
                .map(|item| child(listed, item, &paths))
                .collect::<Option<Vec<usize>>>()
        };
        Modules {
            children: files.iter().map(declared).collect(),
        }
    }

    pub fn below(&self, at: usize) -> (HashSet<usize>, bool) {
        let (mut found, mut complete, mut next) = (HashSet::new(), true, vec![at]);
        while let Some(current) = next.pop() {
            let Some(children) = &self.children[current] else {
                complete = false;
                continue;
            };
            next.extend(children.iter().copied().filter(|it| found.insert(*it)));
        }
        (found, complete)
    }
}
