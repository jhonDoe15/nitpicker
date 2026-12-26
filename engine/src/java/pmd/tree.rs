//! A tree shaped like PMD's Java tree, built from the tree-sitter tree, so XPath rules written for PMD run as they are.
//! The shape and the attribute names follow PMD's documented node reference and its tree dump.
mod builder;
mod order;
pub mod text;

use crate::engine::source::SourceFile;
use crate::java::pmd::xpath::quick::names::Named;
use crate::java::types::scope::Resolver;
use builder::Builder;
use order::ordered;
use tree_sitter::Node;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(std::sync::Arc<str>),
    Flag(bool),
    Whole(i64),
    Real(f64),
    List(Vec<String>),
}

pub const ROOT: u32 = u32::MAX;

pub struct PNode<'t> {
    pub name: &'static str,
    pub parent: u32,
    pub children: Vec<u32>,
    /// The tree-sitter node this one stands for, when types can be asked about it.
    pub source: Option<Node<'t>>,
    pub start: usize,
    pub end: usize,
    /// Where a finding on this node is reported, when that is not its whole text.
    pub report: Option<(usize, usize)>,
    pub attributes: Vec<(&'static str, Value)>,
}

pub struct PmdTree<'t> {
    /// In document order: a node comes before its children, and those before its next sibling.
    pub nodes: Vec<PNode<'t>>,
    /// The last node below each node; the node itself when it has no children.
    pub last: Vec<u32>,
    /// The nodes of each name, in document order.
    pub named: Named,
    pub numbers: Vec<u32>,
    lines: Vec<usize>,
}

const PLACES: [&str; 4] = ["BeginLine", "BeginColumn", "EndLine", "EndColumn"];

/// Whether an attribute is only for the engine: PMD has none of that name.
fn engine_only(key: &str) -> bool {
    key.starts_with(char::is_lowercase) && key != "containsComment"
}

impl<'t> PmdTree<'t> {
    pub fn build(file: &SourceFile, tree_root: Node<'t>, resolver: &Resolver) -> PmdTree<'t> {
        let (tree, tentative) = Self::assemble(file, tree_root, resolver, std::collections::HashSet::new());
        if tentative.is_empty() {
            return tree;
        }
        let denied = super::coded::out_of_scope(&tree, file, resolver, &tentative);
        if denied.is_empty() {
            return tree;
        }
        Self::assemble(file, tree_root, resolver, denied).0
    }

    /// The tree, with the names that stand before a dot and only a pattern variable makes a variable: PMD's flow
    /// scoping of pattern variables decides those, and a second build reads the ones it does not see as ambiguous.
    fn assemble(
        file: &SourceFile,
        tree_root: Node<'t>,
        resolver: &Resolver,
        denied: std::collections::HashSet<usize>,
    ) -> (PmdTree<'t>, Vec<usize>) {
        let mut builder = Builder::new(file, resolver, denied);
        builder.unit(tree_root);
        builder.end_types_where_their_token_ends();
        let mut lines = vec![0];
        lines.extend(
            file.text
                .bytes()
                .enumerate()
                .filter(|(_, byte)| *byte == b'\n')
                .map(|(at, _)| at + 1),
        );
        super::xpath::attributes::defaults::fill(&mut builder.nodes);
        let (nodes, last) = ordered(builder.nodes);
        let (named, numbers) = Named::of(nodes.iter().map(|node| node.name));
        (
            PmdTree {
                nodes,
                last,
                named,
                numbers,
                lines,
            },
            builder.tentative,
        )
    }

    /// Line and column as PMD counts them: both from 1, columns in UTF-16 units.
    pub fn place(&self, file: &SourceFile, byte: usize) -> (usize, usize) {
        let byte = (0..=byte.min(file.text.len()))
            .rev()
            .find(|at| file.text.is_char_boundary(*at))
            .unwrap_or(0);
        let line = self.lines.partition_point(|start| *start <= byte) - 1;
        (line + 1, file.text[self.lines[line]..byte].encode_utf16().count() + 1)
    }

    pub fn attribute(&self, file: &SourceFile, id: u32, name: &str) -> Option<Value> {
        let node = &self.nodes[id as usize];
        if let Some((_, value)) = node.attributes.iter().find(|(key, _)| *key == name) {
            return Some(value.clone());
        }
        let (start, end) = node.report.unwrap_or((node.start, node.end));
        let whole = |value: usize| Some(Value::Whole(value as i64));
        if node.parent == ROOT && end > 0 && name.starts_with("End") {
            // The file ends with its last character, a line break included.
            let (line, column) = self.place(file, end - 1);
            return whole(if name == "EndLine" { line } else { column + 1 });
        }
        match name {
            "BeginLine" => whole(self.place(file, start).0),
            "BeginColumn" => whole(self.place(file, start).1),
            "EndLine" => whole(self.place(file, end).0),
            "EndColumn" => whole(self.place(file, end).1),
            // Every node has an image for XPath; it is empty where PMD keeps none.
            "Image" => Some(Value::Text("".into())),
            _ => None,
        }
    }

    /// The image PMD keeps for a node, which a rule message shows in place of `{0}`; PMD keeps none for most nodes.
    pub fn image(&self, id: u32) -> Option<std::sync::Arc<str>> {
        let node = &self.nodes[id as usize];
        let named = match node.name {
            "VariableId"
            | "VariableAccess"
            | "FieldAccess"
            | "AmbiguousName"
            | "TypeParameter"
            | "MethodDeclaration"
            | "ConstructorDeclaration" => "Name",
            "MethodCall" => "MethodName",
            "ClassDeclaration"
            | "EnumDeclaration"
            | "RecordDeclaration"
            | "AnnotationTypeDeclaration"
            | "ClassType" => "SimpleName",
            _ => "Image",
        };
        [named, "Image"]
            .iter()
            .find_map(|key| match node.attributes.iter().find(|(name, _)| name == key) {
                Some((_, Value::Text(text))) => Some(text.clone()),
                _ => None,
            })
    }

    pub fn works_out(name: &str) -> bool {
        name == "Image" || PLACES.contains(&name)
    }

    /// The name of an attribute as the tree keeps it, when the node has it.
    pub fn attribute_key(&self, id: u32, name: &str) -> Option<&'static str> {
        let node = &self.nodes[id as usize];
        node.attributes
            .iter()
            .map(|(key, _)| *key)
            .filter(|key| !engine_only(key))
            .chain(PLACES)
            .chain(["Image"])
            .find(|key| *key == name)
    }

    pub fn attribute_names(&self, id: u32) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = self.nodes[id as usize]
            .attributes
            .iter()
            .map(|(key, _)| *key)
            .filter(|key| !engine_only(key))
            .collect();
        names.extend(["BeginLine", "BeginColumn", "EndLine", "EndColumn"]);
        names
    }
}
