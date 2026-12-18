//! A Python pattern: snippet parsed via Ruff's parser once and compared against `PythonTree` nodes.
//! `$X` matches any single node, `$$$X` matches any run of nodes in a list, and repeated names must match
//! identical code. A pattern may omit decorators, type parameters and return annotations on definitions.
use crate::custom::language::python::{MANY, ONE};
use crate::python::tree::PythonTree;
use ruff_python_ast::PythonVersion;

pub enum Meta {
    One(String),
    Many(String),
}

pub struct Pat {
    pub kind: &'static str,
    field: Option<&'static str>,
    marks: String,
    text: String,
    pub meta: Option<Meta>,
    kids: Vec<Pat>,
}

#[derive(Clone)]
pub struct Bound {
    pub nodes: Vec<u32>,
}

pub type Env<'p> = Vec<(&'p str, Bound)>;

const OPTIONAL_FIELDS: &[&str] = &["decorators", "type_params", "returns", "annotation"];

pub use crate::custom::java::pattern::evened;

fn meta_of(text: &str) -> Option<Meta> {
    let valid = |rest: &str| {
        !rest.is_empty()
            && rest.chars().all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_')
    };
    if let Some(rest) = text.strip_prefix(MANY).filter(|rest| valid(rest)) {
        return Some(Meta::Many(rest.to_string()));
    }
    text.strip_prefix(ONE).filter(|rest| valid(rest)).map(|rest| Meta::One(rest.to_string()))
}

fn own(tree: &PythonTree, text: &str, id: u32) -> Pat {
    let node = &tree.nodes[id as usize];
    let kids: Vec<Pat> = node.children.iter().map(|kid| own(tree, text, *kid)).collect();
    let written = evened(tree.source(text, id));
    let meta = meta_of(&written);
    Pat { kind: node.kind, field: node.field, marks: node.marks.clone(), text: written, meta, kids }
}

/// Compiles a Python pattern snippet into a `Pat`, requiring it to parse as one node.
pub fn compile(snippet: &str) -> Result<Pat, String> {
    let (text, start, end) = crate::custom::language::python::placed(snippet)?;
    let file = crate::python::parse_source("pattern.py", text.clone(), PythonVersion::latest())
        .map_err(|_| "the pattern does not parse".to_string())?;
    let built = PythonTree::of(&file);
    let mut matched: Vec<usize> = built
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.start == start && node.end == end && node.kind != "Module" && node.kind != "Block")
        .map(|(idx, _)| idx)
        .collect();
    if matched.is_empty() {
        return Err("it is more than one Python node; write one expression, statement, function or class".into());
    }
    if matched.len() >= 2 && built.nodes[matched[0]].kind == "ExprStmt" {
        matched.remove(0);
    }
    let root = matched[0];
    let mut pattern = own(&built, &text, root as u32);
    if meta_of(&crate::custom::language::python::spelled(snippet.trim())).is_none() {
        pattern.meta = None;
    }
    Ok(pattern)
}

impl Pat {
    pub fn kinds(&self) -> Option<Vec<&'static str>> {
        self.meta.is_none().then(|| vec![self.kind])
    }

    pub fn kind(&self) -> Option<&'static str> {
        self.meta.is_none().then_some(self.kind)
    }

    fn writes(&self, field: Option<&str>, kind: &str) -> bool {
        self.kids.iter().any(|kid| kid.kind == kind || (field.is_some() && kid.field == field))
    }
}

pub struct Compare<'a> {
    pub tree: &'a PythonTree,
    pub text: &'a str,
}

impl<'p> Compare<'_> {
    fn bind(&self, name: &'p str, taken: Bound, env: &mut Env<'p>) -> bool {
        if name == "_" {
            return true;
        }
        if let Some((_, earlier)) = env.iter().find(|(seen, _)| *seen == name) {
            return earlier.nodes.len() == taken.nodes.len()
                && earlier.nodes.iter().zip(&taken.nodes).all(|(left, right)| self.same(*left, *right));
        }
        env.push((name, taken));
        true
    }

    pub fn node(&self, pattern: &'p Pat, id: u32, env: &mut Env<'p>) -> bool {
        if let Some(Meta::One(name) | Meta::Many(name)) = &pattern.meta {
            return self.bind(name, Bound { nodes: vec![id] }, env);
        }
        let node = &self.tree.nodes[id as usize];
        if pattern.kind != node.kind || pattern.marks != node.marks {
            return false;
        }
        if pattern.kids.is_empty() && node.children.is_empty() {
            return pattern.text == evened(self.tree.source(self.text, id));
        }
        let kids: Vec<u32> = node
            .children
            .iter()
            .copied()
            .filter(|kid| {
                let found = &self.tree.nodes[*kid as usize];
                let optional = found.field.is_some_and(|field| OPTIONAL_FIELDS.contains(&field));
                !optional || pattern.writes(found.field, found.kind)
            })
            .collect();
        self.list(&pattern.kids, &kids, env)
    }

    fn list(&self, written: &'p [Pat], found: &[u32], env: &mut Env<'p>) -> bool {
        let Some((first, rest)) = written.split_first() else { return found.is_empty() };
        if let Some(Meta::Many(name)) = &first.meta {
            if rest.is_empty() {
                return self.bind(name, Bound { nodes: found.to_vec() }, env);
            }
            let fixed = rest.iter().filter(|item| !matches!(item.meta, Some(Meta::Many(_)))).count();
            for split in 0..=found.len().saturating_sub(fixed) {
                let mark = env.len();
                if self.bind(name, Bound { nodes: found[..split].to_vec() }, env)
                    && self.list(rest, &found[split..], env)
                {
                    return true;
                }
                env.truncate(mark);
            }
            return false;
        }
        let Some((head, tail)) = found.split_first() else { return false };
        if first.field != self.tree.nodes[*head as usize].field {
            return false;
        }
        let mark = env.len();
        if self.node(first, *head, env) && self.list(rest, tail, env) {
            return true;
        }
        env.truncate(mark);
        false
    }

    pub fn same(&self, left: u32, right: u32) -> bool {
        let (one, other) = (&self.tree.nodes[left as usize], &self.tree.nodes[right as usize]);
        if one.kind != other.kind || one.marks != other.marks || one.children.len() != other.children.len() {
            return false;
        }
        if one.children.is_empty() {
            return evened(self.tree.source(self.text, left)) == evened(self.tree.source(self.text, right));
        }
        one.children.iter().zip(&other.children).all(|(one, other)| {
            self.tree.nodes[*one as usize].field == self.tree.nodes[*other as usize].field && self.same(*one, *other)
        })
    }
}
