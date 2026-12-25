//! The one tree-sitter walker of the near-duplicate units: it reads a language's `Grammar` table, and a language's
//! `Hooks` answer the few node kinds a table cannot describe.
use super::grammar::{Grammar, Part, Shape, Value};
use super::tree::{TreeNode, none};
use super::{Unit, UnitNames, token_count};
use crate::engine::source::{SourceFile, children, named_children, walk};
use std::collections::HashSet;
use tree_sitter::Node;

/// What a language converts itself, before its table is read. `None` leaves the node to the table.
pub trait Hooks {
    fn expression(&self, _walker: &Walker, _node: Node) -> Option<TreeNode> {
        None
    }
    fn statement(&self, _walker: &Walker, _node: Node) -> Option<TreeNode> {
        None
    }
    /// The label of a unit; `None`: the text of its name field.
    fn label(&self, _node: Node) -> Option<String> {
        None
    }
    fn item(&self, _walker: &Walker, _node: Node) -> Option<String> {
        None
    }
    /// Whether no override can change the unit.
    fn is_final(&self, _node: Node) -> bool {
        true
    }
}

pub struct Walker<'f> {
    pub file: &'f SourceFile,
    pub grammar: &'f Grammar,
    hooks: &'f dyn Hooks,
    bound: HashSet<String>,
}

/// The names a pattern declares: every plain name outside what it reads.
fn declared_in(file: &SourceFile, grammar: &Grammar, pattern: Node, found: &mut HashSet<String>) {
    let name = file.text_of(pattern);
    if pattern.kind() == grammar.identifier && !(grammar.upper_case_constants && name.starts_with(char::is_uppercase)) {
        found.insert(name.to_string());
    }
    let read: Vec<Node> = grammar
        .pattern_reads
        .iter()
        .filter_map(|field| pattern.child_by_field_name(field))
        .collect();
    for child in children(pattern).into_iter().filter(|child| !read.contains(child)) {
        declared_in(file, grammar, child, found);
    }
}

/// The names the declaring nodes under `node` declare.
fn declared(file: &SourceFile, grammar: &Grammar, node: Node) -> HashSet<String> {
    let mut found = HashSet::new();
    walk(node, |inner| {
        let pattern = match grammar
            .declares
            .iter()
            .find(|(kind, _)| *kind == inner.kind())
            .map(|(_, field)| *field)
        {
            Some("") => Some(inner),
            Some(field) => inner.child_by_field_name(field),
            None => None,
        };
        if let Some(pattern) = pattern {
            declared_in(file, grammar, pattern, &mut found);
        }
    });
    found
}

fn shape<'g>(table: &'g [(&'static str, Shape)], kind: &str) -> Option<&'g Shape> {
    table.iter().find(|(listed, _)| *listed == kind).map(|(_, shape)| shape)
}

impl Walker<'_> {
    pub fn at(&self, kind: &'static str, node: Node, children: Vec<TreeNode>) -> TreeNode {
        super::tree::at(kind, node, children)
    }

    pub fn valued(
        &self,
        kind: &'static str,
        value: impl Into<String>,
        node: Node,
        children: Vec<TreeNode>,
    ) -> TreeNode {
        super::tree::valued(kind, value, node, children)
    }

    /// The source text of `node` with every run of white space folded to one space.
    pub fn text(&self, node: Node) -> String {
        self.file.text_of(node).split_whitespace().collect::<Vec<_>>().join(" ")
    }

    pub fn opaque(&self, kind: &'static str, node: Node) -> TreeNode {
        let value = format!("{}:{}", node.kind(), self.text(node));
        let tree = self.standing(self.valued(kind, value, node, Vec::new()), node);
        if kind == "expression" {
            self.snippet(tree, node)
        } else {
            tree
        }
    }

    /// `tree` with the start of the source text of `node`.
    pub fn snippet(&self, mut tree: TreeNode, node: Node) -> TreeNode {
        let length = self.grammar.snippet;
        tree.text = Some(self.text(node).chars().take(length).collect());
        tree
    }

    /// The children of `node` the unit reads: the named ones and the grammar's wildcard.
    pub fn kids<'t>(&self, node: Node<'t>) -> Vec<Node<'t>> {
        let read = |kid: &Node| {
            (kid.is_named() || self.grammar.wildcard == Some(kid.kind())) && !self.grammar.skipped.contains(&kid.kind())
        };
        children(node).into_iter().filter(read).collect()
    }

    pub fn name(&self, node: Node) -> TreeNode {
        let text = self.file.text_of(node).to_string();
        let binding = if self.bound.contains(&text) { "bound" } else { "free" };
        let name = TreeNode {
            binding: Some(binding),
            text: Some(text.clone()),
            ..self.valued("name", text, node, Vec::new())
        };
        if binding == "free" {
            self.standing(name, node)
        } else {
            name
        }
    }

    pub fn binds(&self, name: &str) -> bool {
        self.bound.contains(name)
    }

    fn standing(&self, tree: TreeNode, node: Node) -> TreeNode {
        TreeNode {
            item: self.hooks.item(self, node),
            ..tree
        }
    }

    pub fn field(&self, node: Node, field: &str) -> TreeNode {
        node.child_by_field_name(field)
            .map_or_else(none, |child| self.expression(child))
    }

    pub fn type_of(&self, node: Node, field: &str) -> TreeNode {
        node.child_by_field_name(field).map_or_else(none, |kind| {
            self.standing(self.valued("type", self.text(kind), kind, Vec::new()), kind)
        })
    }

    pub fn part(&self, node: Node, part: &Part) -> Vec<TreeNode> {
        let nth = |list: Vec<Node>, at: usize| list.get(at).map_or_else(none, |child| self.expression(*child));
        vec![match part {
            Part::Field(field) => self.field(node, field),
            Part::Child(at) => nth(self.kids(node), *at),
            Part::This => self.at("this", node, Vec::new()),
            Part::Each(field) => {
                return node
                    .child_by_field_name(field)
                    .map(|list| self.kids(list).into_iter().map(|kid| self.expression(kid)).collect())
                    .unwrap_or_default();
            }
        }]
    }

    fn value(&self, node: Node, value: &Value) -> Option<String> {
        match value {
            Value::None => None,
            Value::Fixed(text) => Some(text.to_string()),
            Value::Operator(field) => Some(
                node.child_by_field_name(field)
                    .map_or_else(String::new, |operator| operator.kind().to_string()),
            ),
            Value::Text(field) => Some(
                node.child_by_field_name(field)
                    .map_or_else(String::new, |child| self.text(child)),
            ),
        }
    }

    fn shaped(&self, node: Node, shape: &Shape) -> TreeNode {
        match shape {
            Shape::Name => self.name(node),
            Shape::FreeName => {
                let name = self.standing(self.valued("name", self.text(node), node, Vec::new()), node);
                TreeNode {
                    binding: Some("free"),
                    text: Some(self.text(node)),
                    ..name
                }
            }
            Shape::This => self.at("this", node, Vec::new()),
            Shape::Literal(literal) => TreeNode {
                literal: Some(literal),
                ..self.valued("literal", self.file.text_of(node), node, Vec::new())
            },
            Shape::Type => self.standing(self.valued("type", self.text(node), node, Vec::new()), node),
            Shape::Inner => self
                .kids(node)
                .first()
                .map_or_else(none, |inner| self.expression(*inner)),
            Shape::Opaque => self.opaque("expression", node),
            Shape::Node {
                kind,
                value,
                parts,
                snippet,
            } => {
                let children = parts.iter().flat_map(|part| self.part(node, part)).collect();
                let tree = TreeNode {
                    value: self.value(node, value),
                    ..self.at(kind, node, children)
                };
                let tree = if *kind == "member" {
                    self.standing(tree, node)
                } else {
                    tree
                };
                if *snippet { self.snippet(tree, node) } else { tree }
            }
        }
    }

    pub fn expression(&self, node: Node) -> TreeNode {
        if let Some(tree) = self.hooks.expression(self, node) {
            return tree;
        }
        if let Some(shape) = shape(self.grammar.expressions, node.kind()) {
            return self.shaped(node, shape);
        }
        if self.grammar.types.holds(node.kind()) {
            return self.shaped(node, &Shape::Type);
        }
        match self.kids(node).as_slice() {
            [] => self.opaque("expression", node),
            parts => self.snippet(
                self.valued(
                    "expression",
                    node.kind(),
                    node,
                    parts.iter().map(|part| self.expression(*part)).collect(),
                ),
                node,
            ),
        }
    }

    pub fn statement(&self, node: Node) -> TreeNode {
        if let Some(tree) = self.hooks.statement(self, node) {
            return tree;
        }
        match shape(self.grammar.statements, node.kind()) {
            Some(shape) => self.shaped(node, shape),
            None => self.at("evaluate", node, vec![self.expression(node)]),
        }
    }

    /// The statements of a block; with `returns`, a last statement that gives a value is returned.
    pub fn block(&self, block: Node, returns: bool) -> TreeNode {
        let grammar = self.grammar;
        let kids = self.kids(block);
        let mut children = Vec::new();
        for (index, kid) in kids.iter().enumerate() {
            let kind = kid.kind();
            if grammar.ignored.contains(&kind) {
                continue;
            }
            if grammar.wrappers.contains(&kind) {
                children.extend(named_children(*kid).first().map(|inner| self.statement(*inner)));
            } else if grammar.opaque_statements.holds(kind) {
                children.push(self.opaque("statement", *kid));
            } else if returns && index + 1 == kids.len() && !grammar.no_value.contains(&kind) {
                children.push(self.at("return", *kid, vec![self.expression(*kid)]));
            } else {
                children.push(self.statement(*kid));
            }
        }
        self.at("block", block, children)
    }

    /// The block in `field` of `node`, or an empty block at `node`.
    pub fn body(&self, node: Node, field: &str) -> TreeNode {
        node.child_by_field_name(field)
            .map_or_else(|| self.at("block", node, Vec::new()), |body| self.block(body, false))
    }

    pub fn parameters(&self, list: Node) -> TreeNode {
        let mut children = Vec::new();
        for parameter in self.kids(list) {
            let target = match self
                .grammar
                .parameters
                .iter()
                .find(|(kind, _)| *kind == parameter.kind())
            {
                Some((_, part)) => self.part(parameter, part).into_iter().next().unwrap_or_else(none),
                None => self.expression(parameter),
            };
            children.push(self.at(
                "parameter",
                parameter,
                vec![self.type_of(parameter, self.grammar.parameter_type), target],
            ));
        }
        self.at("parameters", list, children)
    }

    fn function(&self, node: Node) -> TreeNode {
        let functions = &self.grammar.functions;
        let parameters = node
            .child_by_field_name(functions.parameters)
            .map_or_else(none, |list| self.parameters(list));
        let body = node
            .child_by_field_name(functions.body)
            .map_or_else(none, |body| self.block(body, true));
        let modifiers = functions
            .modifiers
            .and_then(|kind| named_children(node).into_iter().find(|kid| kid.kind() == kind))
            .map(|kid| self.text(kid));
        TreeNode {
            value: modifiers,
            ..self.at(
                "function",
                node,
                vec![self.type_of(node, functions.result), parameters, body],
            )
        }
    }
}

/// The units of the file's functions with a body, in the order of the source, with the grammar's table and the
/// language's hooks.
pub fn units(file: &SourceFile, display: &str, grammar: &Grammar, hooks: &dyn Hooks) -> Vec<Unit> {
    let functions = &grammar.functions;
    let mut roots = Vec::new();
    walk(file.tree.root_node(), |node| {
        if functions.kinds.contains(&node.kind()) && node.child_by_field_name(functions.body).is_some() {
            roots.push(node);
        }
    });
    let mut names = UnitNames::default();
    roots
        .into_iter()
        .map(|node| {
            let label = hooks.label(node).unwrap_or_else(|| {
                node.child_by_field_name(functions.name)
                    .map_or_else(|| node.kind().to_string(), |name| file.text_of(name).to_string())
            });
            let walker = Walker {
                file,
                grammar,
                hooks,
                bound: declared(file, grammar, node),
            };
            let tree = walker.function(node);
            Unit::of(
                display,
                names.next(label),
                token_count(file.text_of(node), grammar.quotes),
                hooks.is_final(node),
                tree,
            )
        })
        .collect()
}
