//! A Rust pattern: the snippet read into the rule tree once and compared with the nodes of each file. `$X` takes
//! any one node, `$$$X` any run of nodes in a list, and a name used twice must take the same code both times. A
//! pattern may leave out what a declaration has besides its shape: visibility, `async`/`unsafe`/`const`, generic
//! parameters, a `where` clause, a return type, the type of a `let` and attributes.
use crate::custom::language::rust::{MANY, ONE};
use crate::rust::tree::RustTree;

pub enum Meta {
    One(String),
    Many(String),
}

pub struct Pat {
    pub kind: &'static str,
    field: Option<&'static str>,
    marks: String,
    /// The snippet's text of this node with its spacing evened out; compared only for nodes without children.
    text: String,
    pub meta: Option<Meta>,
    kids: Vec<Pat>,
}

#[derive(Clone)]
pub struct Bound {
    pub nodes: Vec<u32>,
}

pub type Env<'p> = Vec<(&'p str, Bound)>;

const OPTIONAL_FIELDS: &[&str] = &["return_type", "type_parameters"];
const OPTIONAL_KINDS: &[&str] = &[
    "visibility_modifier",
    "function_modifiers",
    "where_clause",
    "attribute_item",
    "inner_attribute_item",
];
const LET_TYPE: (&str, &str) = ("let_declaration", "type");

pub use crate::custom::java::pattern::evened;

fn meta_of(text: &str) -> Option<Meta> {
    let valid = |rest: &str| {
        !rest.is_empty()
            && rest
                .chars()
                .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_')
    };
    if let Some(rest) = text.strip_prefix(MANY).filter(|rest| valid(rest)) {
        return Some(Meta::Many(rest.to_string()));
    }
    text.strip_prefix(ONE)
        .filter(|rest| valid(rest))
        .map(|rest| Meta::One(rest.to_string()))
}

/// The metavariable a node's whole text is, as written or in a form `language::rust::placed` gave it so it reads in
/// its place (`$X;`, `$X,`, `$X!{}`, `$X: __NpAny`, `$X => __NpAny`).
fn standing(written: &str) -> Option<Meta> {
    let bare = written.trim_end_matches([';', ',']);
    let bare = bare
        .strip_suffix("!{}")
        .or_else(|| bare.strip_suffix(":__NpAny"))
        .or_else(|| bare.strip_suffix("=>__NpAny"))
        .unwrap_or(bare);
    meta_of(bare)
}

fn own(tree: &RustTree, text: &str, id: u32) -> Pat {
    let node = &tree.nodes[id as usize];
    let kids: Vec<Pat> = node.children.iter().map(|kid| own(tree, text, *kid)).collect();
    let written = evened(tree.source(text, id));
    let meta = standing(&written);
    Pat {
        kind: node.kind,
        field: node.field,
        marks: node.marks.clone(),
        text: written,
        meta,
        kids,
    }
}

/// Reads a snippet into a pattern, or says why it cannot be one: it must be one whole node.
pub fn compile(snippet: &str) -> Result<Pat, String> {
    let (text, start, end) = crate::custom::language::rust::placed(snippet)?;
    let tree = crate::engine::runner::parse_text(&text, &crate::rust::Rust).ok_or("the pattern does not parse")?;
    let file = crate::engine::source::SourceFile {
        path: "pattern.rs".into(),
        text: text.clone(),
        tree,
        names: Default::default(),
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let built = RustTree::of(&file);
    let ends = |node_end: usize| node_end == end || (node_end == end + 1 && text[end..].starts_with(';'));
    let fits = |node: &crate::rust::tree::Node| node.start == start && ends(node.end) && node.kind != "source_file";
    let Some(root) = built.nodes.iter().position(fits) else {
        return Err("it is more than one Rust node; write one expression, statement, item or type".into());
    };
    let mut pattern = own(&built, &text, root as u32);
    if meta_of(&spelled_alone(snippet)).is_none() {
        pattern.meta = None;
    }
    Ok(pattern)
}

pub fn python(snippet: &str) -> Result<Pat, String> {
    let text = crate::custom::language::rust::spelled(snippet.trim());
    let tree = crate::python::tree::parse(&text)?;
    let root = tree
        .nodes
        .iter()
        .position(|n| n.start == 0 && n.end == text.len() && !matches!(n.kind, "ModModule" | "StmtExpr"))
        .ok_or("write one Python expression or statement")?;
    Ok(own(&tree, &text, root as u32))
}

fn spelled_alone(snippet: &str) -> String {
    crate::custom::language::rust::spelled(snippet.trim().trim_end_matches(';').trim())
}

impl Pat {
    /// The kinds of file node the pattern can match, or none when its root is a metavariable.
    pub fn kinds(&self) -> Option<Vec<&'static str>> {
        self.meta.is_none().then(|| vec![self.kind])
    }

    pub fn kind(&self) -> Option<&'static str> {
        self.meta.is_none().then_some(self.kind)
    }

    fn writes(&self, field: Option<&str>, kind: &str) -> bool {
        self.kids
            .iter()
            .any(|kid| kid.kind == kind || (field.is_some() && kid.field == field))
    }
}

pub struct Compare<'a> {
    pub tree: &'a RustTree,
    pub text: &'a str,
}

impl<'p> Compare<'_> {
    fn bind(&self, name: &'p str, taken: Bound, env: &mut Env<'p>) -> bool {
        if name == "_" {
            return true;
        }
        if let Some((_, earlier)) = env.iter().find(|(seen, _)| *seen == name) {
            return earlier.nodes.len() == taken.nodes.len()
                && earlier
                    .nodes
                    .iter()
                    .zip(&taken.nodes)
                    .all(|(left, right)| self.same(*left, *right));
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
                let optional = OPTIONAL_KINDS.contains(&found.kind)
                    || found
                        .field
                        .is_some_and(|field| OPTIONAL_FIELDS.contains(&field) || (node.kind, field) == LET_TYPE);
                !optional || pattern.writes(found.field, found.kind)
            })
            .collect();
        self.list(&pattern.kids, &kids, env)
    }

    fn list(&self, written: &'p [Pat], found: &[u32], env: &mut Env<'p>) -> bool {
        let Some((first, rest)) = written.split_first() else {
            return found.is_empty();
        };
        if let Some(Meta::Many(name)) = &first.meta {
            if rest.is_empty() {
                return self.bind(name, Bound { nodes: found.to_vec() }, env);
            }
            let fixed = rest
                .iter()
                .filter(|item| !matches!(item.meta, Some(Meta::Many(_))))
                .count();
            for split in 0..=found.len().saturating_sub(fixed) {
                let mark = env.len();
                if self.bind(
                    name,
                    Bound {
                        nodes: found[..split].to_vec(),
                    },
                    env,
                ) && self.list(rest, &found[split..], env)
                {
                    return true;
                }
                env.truncate(mark);
            }
            return false;
        }
        let Some((head, tail)) = found.split_first() else {
            return false;
        };
        let mark = env.len();
        if self.node(first, *head, env) && self.list(rest, tail, env) {
            return true;
        }
        env.truncate(mark);
        false
    }

    /// Whether two nodes of the file are the same code, whatever their spacing and comments.
    pub fn same(&self, left: u32, right: u32) -> bool {
        let (one, other) = (&self.tree.nodes[left as usize], &self.tree.nodes[right as usize]);
        if one.kind != other.kind || one.marks != other.marks || one.children.len() != other.children.len() {
            return false;
        }
        if one.children.is_empty() {
            return evened(self.tree.source(self.text, left)) == evened(self.tree.source(self.text, right));
        }
        one.children
            .iter()
            .zip(&other.children)
            .all(|(one, other)| self.same(*one, *other))
    }
}
