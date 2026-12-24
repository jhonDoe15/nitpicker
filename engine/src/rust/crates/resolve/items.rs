use super::{Home, Lookup, Model, Place, holder, module_holder, segments};
use crate::engine::source::{SourceFile, parent};
use crate::rust::crates::{manifest, normal, scope};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tree_sitter::Node;

const PATH_SEPARATOR: &str = "::";

#[derive(Clone, Debug, PartialEq)]
pub(in crate::rust) struct Site {
    pub file: PathBuf,
    pub within: Vec<String>,
    pub name: String,
}

pub(in crate::rust) struct Standing {
    pub id: String,
    pub rest: Vec<String>,
    pub site: Option<Site>,
}

fn folded(path: &Path) -> String {
    path.display().to_string().replace(char::is_whitespace, "_")
}

fn joined(parts: &[String]) -> String {
    parts.iter().map(|part| format!("{PATH_SEPARATOR}{part}")).collect()
}

fn named_once(path: &[String]) -> &[String] {
    match path {
        [name, again, _, ..] if name == again => &path[1..],
        _ => path,
    }
}

fn declared_at(home: &Home, path: &[String]) -> Option<Standing> {
    let root = home.package.crates.get(home.root)?;
    let prefix = folded(&root.root);
    let depth = (0..=path.len()).rev().find(|depth| root.module(&path[..*depth]).is_some())?;
    let Some((name, rest)) = path[depth..].split_first() else {
        return Some(Standing { id: format!("{prefix}{}", joined(path)), rest: Vec::new(), site: None });
    };
    let file = root.module(&path[..depth])?.file.clone();
    let holds = |depth: &usize| root.module(&path[..*depth]).is_some_and(|module| module.file == file);
    let outermost = (0..=depth).rev().take_while(holds).last().unwrap_or(depth);
    let site = Site { file, within: path[outermost..depth].to_vec(), name: name.clone() };
    Some(Standing { id: format!("{prefix}{}", joined(&path[..=depth])), rest: rest.to_vec(), site: Some(site) })
}

impl<'f> Model<'f> {
    pub(in crate::rust) fn laid_out(file: &'f SourceFile) -> Model<'f> {
        let path = normal(Path::new(&file.path));
        let package = manifest::of(&path).or_else(|| manifest::assumed(&path));
        Model::in_package(file, package, Rc::default())
    }

    pub(in crate::rust) fn standing(&self, node: Node<'f>, written: &str) -> Option<Standing> {
        let path = segments(written)?;
        let first = path.first()?;
        if first == "Self" || first == "$crate" || self.declared_in_block(node, first) {
            return None;
        }
        match self.looked_up(node, &path, &[])? {
            Lookup::Found(Place { home: Some(home), path }) => declared_at(&home, &path),
            Lookup::Found(Place { home: None, path }) => {
                Some(Standing { id: named_once(&path).join(PATH_SEPARATOR), rest: Vec::new(), site: None })
            }
            Lookup::Absent => None,
            Lookup::Unknown => self.outside_the_tree(node, &path),
        }
    }

    fn declared_in_block(&self, node: Node<'f>, name: &str) -> bool {
        let mut at = holder(node);
        while let Some(block) = at.filter(|block| !module_holder(*block)) {
            if self.lexical(block).items.contains(name) {
                return true;
            }
            at = parent(block).and_then(holder);
        }
        false
    }

    fn outside_the_tree(&self, node: Node<'f>, path: &[String]) -> Option<Standing> {
        let (name, rest) = path.split_first()?;
        let mut module = holder(node)?;
        while !module_holder(module) {
            module = holder(parent(module)?)?;
        }
        if self.home.is_some() || !self.lexical(module).items.contains(name) {
            return None;
        }
        let mut within = Vec::new();
        let mut at = Some(module);
        while let Some(inner) = at {
            if let Some(name) = inner.child_by_field_name("name").filter(|_| inner.kind() == "mod_item") {
                within.insert(0, scope::plain(self.file.text_of(name)));
            }
            at = parent(inner);
        }
        let file = normal(Path::new(&self.file.path));
        let id = format!("{}{}{PATH_SEPARATOR}{name}", folded(&file), joined(&within));
        Some(Standing { id, rest: rest.to_vec(), site: Some(Site { file, within, name: name.clone() }) })
    }
}
