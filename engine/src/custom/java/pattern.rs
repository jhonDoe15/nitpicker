//! A Java pattern: the snippet read into PMD's tree once, kept as an owned tree, and compared with the nodes of
//! each file. `$X` takes any one node or name, `$$$X` any run of nodes in a list, and a name used twice must take
//! the same code both times.
use crate::java::pmd::tree::{PmdTree, Value};
use std::sync::Arc;

pub enum Meta {
    One(String),
    Many(String),
}

pub struct Pat {
    pub name: &'static str,
    /// The attributes the snippet writes, which a node must have too.
    attrs: Vec<(&'static str, Value)>,
    /// The snippet's text of this node with its spacing evened out.
    text: String,
    pub meta: Option<Meta>,
    /// No metavariable at or below this node.
    plain: bool,
    kids: Vec<Pat>,
}

/// What a metavariable took: nodes of the file, and the name it stands for when it took a name.
#[derive(Clone)]
pub struct Bound {
    pub nodes: Vec<u32>,
    pub text: Option<Arc<str>>,
}

pub type Env<'p> = Vec<(&'p str, Bound)>;

/// Attributes that the code writes, as against those PMD works out from where the node sits.
pub(crate) const WRITTEN: &[&str] = &[
    "Name",
    "MethodName",
    "SimpleName",
    "Operator",
    "Image",
    "Kind",
    "ImportedName",
    "ImportOnDemand",
    "Label",
    "prefix",
    "Diamond",
    "Varargs",
    "ArrayDepth",
    "True",
    "LowerBound",
    "Default",
];

/// Kinds a dotted name can take depending on what the type resolver knows of it; they match by their text.
pub const NAMES: &[&str] = &["AmbiguousName", "VariableAccess", "FieldAccess", "TypeExpression"];

/// Kinds of children that a pattern may leave out: what a method throws, and its type parameters.
const UNWRITTEN: &[&str] = &["ThrowsList", "TypeParameters"];

pub fn meta_name(text: &str) -> Option<Meta> {
    let (rest, many) = match text.strip_prefix("$$$") {
        Some(rest) => (rest, true),
        None => (text.strip_prefix('$')?, false),
    };
    let valid = rest.starts_with(|first: char| first.is_ascii_uppercase() || first == '_')
        && rest
            .chars()
            .all(|letter| letter.is_ascii_uppercase() || letter.is_ascii_digit() || letter == '_');
    valid.then(|| {
        if many {
            Meta::Many(rest.to_string())
        } else {
            Meta::One(rest.to_string())
        }
    })
}

/// Text with whitespace dropped, except one space between two letters, digits or names.
pub fn evened(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut gap = false;
    for letter in text.chars() {
        if letter.is_whitespace() {
            gap = true;
            continue;
        }
        let word = |letter: char| letter.is_alphanumeric() || letter == '_' || letter == '$';
        if gap && out.chars().last().is_some_and(word) && word(letter) {
            out.push(' ');
        }
        gap = false;
        out.push(letter);
    }
    out
}

fn stored<'v>(tree: &'v PmdTree, id: u32, key: &str) -> Option<&'v Value> {
    tree.nodes[id as usize]
        .attributes
        .iter()
        .find(|(known, _)| *known == key)
        .map(|(_, value)| value)
}

fn written<'v>(tree: &'v PmdTree<'_>, id: u32) -> impl Iterator<Item = (&'static str, &'v Value)> + 'v {
    let node = &tree.nodes[id as usize];
    let import = node.name == "ImportDeclaration";
    node.attributes
        .iter()
        .filter(move |(key, _)| WRITTEN.contains(key) || (import && *key == "Static"))
        .filter(|(key, value)| !(*key == "Label" && matches!(value, Value::Text(label) if label.is_empty())))
        .map(|(key, value)| (*key, value))
}

fn source<'f>(text: &'f str, tree: &PmdTree, id: u32) -> &'f str {
    let node = &tree.nodes[id as usize];
    text.get(node.start..node.end).unwrap_or_default()
}

fn own(tree: &PmdTree, text: &str, id: u32) -> Pat {
    let node = &tree.nodes[id as usize];
    let kids: Vec<Pat> = node.children.iter().map(|kid| own(tree, text, *kid)).collect();
    let named = |key: &str| match stored(tree, id, key) {
        Some(Value::Text(name)) => meta_name(name),
        _ => None,
    };
    let meta = match node.name {
        "VariableAccess" | "AmbiguousName" if kids.is_empty() => named("Name").or_else(|| named("Image")),
        "ClassType" if kids.is_empty() => named("SimpleName"),
        "ExpressionStatement" if kids.len() == 1 => kids[0].meta.as_ref().map(|meta| match meta {
            Meta::One(name) => Meta::One(name.clone()),
            Meta::Many(name) => Meta::Many(name.clone()),
        }),
        _ => None,
    };
    let attrs: Vec<(&'static str, Value)> = written(tree, id).map(|(key, value)| (key, value.clone())).collect();
    let texts_meta = attrs
        .iter()
        .any(|(_, value)| matches!(value, Value::Text(text) if meta_name(text).is_some()));
    let plain = meta.is_none() && !texts_meta && kids.iter().all(|kid| kid.plain);
    let attrs = if node.name == "ModifierList" {
        stored_list(tree, id)
    } else {
        attrs
    };
    Pat {
        name: node.name,
        attrs,
        text: evened(source(text, tree, id)),
        meta,
        plain,
        kids,
    }
}

fn stored_list(tree: &PmdTree, id: u32) -> Vec<(&'static str, Value)> {
    stored(tree, id, "ExplicitModifiers").map_or_default(|value| vec![("ExplicitModifiers", value.clone())])
}

/// Reads a snippet into a pattern, or says why it cannot be one: it must be one whole node.
pub fn compile(snippet: &str) -> Result<Pat, String> {
    let (text, start, end) = crate::custom::language::java::placed(snippet)?;
    let java = crate::java::Java;
    let tree = crate::engine::runner::parse_text(&text, &java).ok_or("the pattern does not parse")?;
    let names = crate::java::grammar::names::escaped(&text, &tree);
    let file = crate::engine::source::SourceFile {
        path: "Pattern.java".into(),
        text: text.clone(),
        tree,
        names,
        lone_returns: Vec::new(),
        above: Default::default(),
        patterns: Default::default(),
    };
    let index = crate::java::types::index::TypeIndex::default();
    let scope = crate::java::types::scope::FileScope::of(&file);
    let resolver = crate::java::types::scope::Resolver::new(&index, &file, &scope);
    let built = PmdTree::build(&file, file.tree.root_node(), &resolver);
    let trivia = |from: usize, to: usize| {
        text.get(from.min(to)..to.max(from)).is_some_and(|between| {
            between
                .chars()
                .all(|letter| letter.is_whitespace() || "();".contains(letter))
        })
    };
    let fits = |node: &crate::java::pmd::tree::PNode| {
        trivia(node.start, start)
            && trivia(end, node.end)
            && !matches!(node.name, "CompilationUnit" | "ModifierList" | "LocalClassStatement")
    };
    let Some(root) = built.nodes.iter().position(fits) else {
        return Err("it is more than one Java node; write one expression, statement, member or declaration".into());
    };
    let root = root as u32;
    let inside = (root..=built.last[root as usize]).map(|id| &built.nodes[id as usize]);
    for node in inside.filter(|node| NAMES.contains(&node.name)) {
        let dotted = node.attributes.iter().any(|(key, value)| {
            matches!(
                (*key, value),
                ("Name" | "Image", Value::Text(name)) if name.contains('.') && name.contains('$')
            )
        });
        if dotted {
            return Err("a metavariable inside a dotted name cannot match; write `$A.name` with one metavariable before the last dot".into());
        }
    }
    Ok(own(&built, &text, root))
}

impl Pat {
    /// The kinds of file node the pattern can match, or none when its root is a metavariable.
    pub fn kinds(&self) -> Option<Vec<&'static str>> {
        match self.meta {
            Some(_) => None,
            None if self.plain && NAMES.contains(&self.name) => Some(NAMES.to_vec()),
            None => Some(vec![self.name]),
        }
    }

    pub fn kind(&self) -> Option<&'static str> {
        self.meta.is_none().then_some(self.name)
    }
}

pub struct Compare<'a, 't> {
    pub tree: &'a PmdTree<'t>,
    pub text: &'a str,
}

impl<'p> Compare<'_, '_> {
    fn bind(&self, name: &'p str, taken: Bound, env: &mut Env<'p>) -> bool {
        if name == "_" {
            return true;
        }
        if let Some((_, earlier)) = env.iter().find(|(seen, _)| *seen == name) {
            return match (&earlier.text, &taken.text) {
                (Some(left), Some(right)) => left == right,
                (None, None) => {
                    earlier.nodes.len() == taken.nodes.len()
                        && earlier
                            .nodes
                            .iter()
                            .zip(&taken.nodes)
                            .all(|(left, right)| self.same(*left, *right))
                }
                (Some(name), None) | (None, Some(name)) => {
                    let nodes = if earlier.text.is_none() {
                        &earlier.nodes
                    } else {
                        &taken.nodes
                    };
                    matches!(nodes.as_slice(), [only] if evened(source(self.text, self.tree, *only)) == evened(name))
                }
            };
        }
        env.push((name, taken));
        true
    }

    pub fn node(&self, pattern: &'p Pat, id: u32, env: &mut Env<'p>) -> bool {
        if let Some(Meta::One(name) | Meta::Many(name)) = &pattern.meta {
            return self.bind(
                name,
                Bound {
                    nodes: vec![id],
                    text: None,
                },
                env,
            );
        }
        let node = &self.tree.nodes[id as usize];
        if pattern.plain && NAMES.contains(&pattern.name) && NAMES.contains(&node.name) {
            return pattern.text == evened(source(self.text, self.tree, id));
        }
        if pattern.name != node.name {
            return false;
        }
        if pattern.name == "ModifierList" {
            return self.modifiers(pattern, id, env);
        }
        for (key, value) in &pattern.attrs {
            let found = stored(self.tree, id, key);
            let fits = match (value, found) {
                (Value::Text(text), Some(Value::Text(name))) => match meta_name(text) {
                    Some(_) => self.bind(
                        text.trim_start_matches('$'),
                        Bound {
                            nodes: vec![id],
                            text: Some(name.clone()),
                        },
                        env,
                    ),
                    None => text == name,
                },
                (value, Some(found)) => value == found,
                (_, None) => false,
            };
            if !fits {
                return false;
            }
        }
        let kids: Vec<u32> = node
            .children
            .iter()
            .copied()
            .filter(|kid| {
                let name = self.tree.nodes[*kid as usize].name;
                !UNWRITTEN.contains(&name) || pattern.kids.iter().any(|written| written.name == name)
            })
            .collect();
        self.list(&pattern.kids, &kids, env)
    }

    /// Modifiers the pattern writes must all be there; a pattern without modifiers or annotations takes any.
    fn modifiers(&self, pattern: &'p Pat, id: u32, env: &mut Env<'p>) -> bool {
        let explicit = |value: Option<&Value>| match value {
            Some(Value::List(items)) => items.clone(),
            _ => Vec::new(),
        };
        let wanted = explicit(pattern.attrs.first().map(|(_, value)| value));
        let found = explicit(stored(self.tree, id, "ExplicitModifiers"));
        if !wanted.iter().all(|modifier| found.contains(modifier)) {
            return false;
        }
        let annotations = &self.tree.nodes[id as usize].children;
        pattern.kids.iter().all(|written| {
            annotations.iter().any(|kid| {
                let mark = env.len();
                let fits = self.node(written, *kid, env);
                if !fits {
                    env.truncate(mark);
                }
                fits
            })
        })
    }

    fn list(&self, written: &'p [Pat], found: &[u32], env: &mut Env<'p>) -> bool {
        let Some((first, rest)) = written.split_first() else {
            return found.is_empty();
        };
        if let Some(Meta::Many(name)) = &first.meta {
            if rest.is_empty() {
                return self.bind(
                    name,
                    Bound {
                        nodes: found.to_vec(),
                        text: None,
                    },
                    env,
                );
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
                        text: None,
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

    /// Whether two nodes of the file are the same code, whatever their spacing.
    pub fn same(&self, left: u32, right: u32) -> bool {
        let (one, other) = (&self.tree.nodes[left as usize], &self.tree.nodes[right as usize]);
        if NAMES.contains(&one.name) && NAMES.contains(&other.name) {
            return evened(source(self.text, self.tree, left)) == evened(source(self.text, self.tree, right));
        }
        one.name == other.name
            && written(self.tree, left).eq(written(self.tree, right))
            && one.children.len() == other.children.len()
            && one
                .children
                .iter()
                .zip(&other.children)
                .all(|(one, other)| self.same(*one, *other))
    }
}
