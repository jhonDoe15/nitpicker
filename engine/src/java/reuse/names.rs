//! Which names a Java unit declares and what the others stand for: port of `tree/names.mts`. A name the unit declares
//! is `bound`; any other is `free`, and takes the qualified name of the field, method or import it leads to.
use super::nodes::{annotated_rest, code_children, field, fields, present, required, stripped, text};
use crate::near::units::{TreeNode, is_space};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

const DECLARING: &[&str] = &[
    "formal_parameter",
    "catch_formal_parameter",
    "variable_declarator",
    "enhanced_for_statement",
    "resource",
    "type_pattern",
    "instanceof_expression",
    "record_pattern_component",
];

/// The package and the single imports of a file.
#[derive(Default)]
pub struct FileScope {
    pub imported: HashMap<String, String>,
    pub package: String,
}

/// The fields and methods a class body names for its units, and the fields that may change between two reads.
#[derive(Default)]
pub struct ClassScope {
    fields: HashMap<String, String>,
    methods: HashMap<String, String>,
    unstable: HashSet<String>,
}

pub struct Names<'a> {
    pub bound: HashSet<String>,
    pub scope: &'a ClassScope,
    pub file: &'a FileScope,
}

fn declared_names(src: &str, node: Node) -> Vec<String> {
    match node.kind() {
        "spread_parameter" => code_children(node)
            .into_iter()
            .find(|child| child.kind() == "variable_declarator")
            .map(|declarator| text(src, required(declarator, "name")).to_string())
            .into_iter()
            .collect(),
        "ERROR" => annotated_rest(src, node).map(|rest| rest.name).into_iter().collect(),
        "lambda_expression" => {
            let parameters = required(node, "parameters");
            if parameters.kind() == "identifier" {
                vec![text(src, parameters).to_string()]
            } else {
                identifiers(src, parameters)
            }
        }
        "type_pattern" => identifiers(src, node),
        kind if DECLARING.contains(&kind) => field(node, "name")
            .map(|name| text(src, name).to_string())
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

fn identifiers(src: &str, node: Node) -> Vec<String> {
    code_children(node)
        .into_iter()
        .filter(|child| child.kind() == "identifier")
        .map(|child| text(src, child).to_string())
        .collect()
}

/// The names declared anywhere under `root`.
pub fn bound_names(src: &str, root: Node) -> HashSet<String> {
    let mut bound = HashSet::new();
    let mut pending = vec![root];
    while let Some(node) = pending.pop() {
        bound.extend(declared_names(src, node));
        pending.extend(code_children(node));
    }
    bound
}

/// What `import_declaration` binds: the simple name, and for a static import the method name too.
fn import_entries(src: &str, declaration: Node) -> Vec<(String, String)> {
    let written = text(src, declaration);
    let after = after_import(written);
    let unterminated = after.strip_suffix(';').unwrap_or(after);
    let full = stripped(unterminated);
    if full.ends_with(".*") {
        return Vec::new();
    }
    let simple = full
        .rsplit_once('.')
        .map_or(full.as_str(), |(_, simple)| simple)
        .to_string();
    if is_static(written) {
        vec![(simple.clone(), full.clone()), (format!("#{simple}()"), full)]
    } else {
        vec![(simple, full)]
    }
}

/// The text after `import` and, when it follows, `static`.
fn after_import(declaration: &str) -> &str {
    let Some(rest) = declaration.strip_prefix("import") else {
        return declaration;
    };
    let trimmed = rest.trim_start_matches(is_space);
    if trimmed.len() == rest.len() {
        return declaration;
    }
    match trimmed.strip_prefix("static") {
        Some(after) => {
            let spaced = after.trim_start_matches(is_space);
            if spaced.len() < after.len() { spaced } else { trimmed }
        }
        None => trimmed,
    }
}

fn is_static(declaration: &str) -> bool {
    let Some(rest) = declaration.strip_prefix("import") else {
        return false;
    };
    let trimmed = rest.trim_start_matches(is_space);
    trimmed.len() < rest.len()
        && trimmed
            .strip_prefix("static")
            .is_some_and(|after| after.chars().next().is_some_and(is_space))
}

pub fn file_scope(src: &str, program: Node) -> FileScope {
    let children = code_children(program);
    let imported = children
        .iter()
        .filter(|child| child.kind() == "import_declaration")
        .flat_map(|declaration| import_entries(src, *declaration))
        .collect();
    let package = children
        .iter()
        .find(|child| child.kind() == "package_declaration")
        .map(|declaration| stripped(text(src, present(code_children(*declaration).first().copied()))))
        .unwrap_or_default();
    FileScope { imported, package }
}

/// Whether `word` stands in `text` as a word of its own.
fn has_word(text: &str, word: &str) -> bool {
    let is_word = |character: char| character.is_ascii_alphanumeric() || character == '_';
    text.match_indices(word).any(|(at, found)| {
        text[..at].chars().next_back().is_none_or(|before| !is_word(before))
            && text[at + found.len()..]
                .chars()
                .next()
                .is_none_or(|after| !is_word(after))
    })
}

/// Whether `name` is an identifier whose first letter passes `first`.
fn starts_with(name: &str, first: impl Fn(char) -> bool) -> bool {
    name.starts_with(first)
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
}

#[derive(Default)]
struct MemberNames {
    fields: Vec<String>,
    methods: Vec<String>,
    unstable: Vec<String>,
}

fn member_names(src: &str, body: Node) -> MemberNames {
    let mut found = MemberNames::default();
    for member in code_children(body) {
        match member.kind() {
            "field_declaration" | "constant_declaration" => {
                let names: Vec<String> = fields(member, "declarator")
                    .into_iter()
                    .map(|declarator| text(src, required(declarator, "name")).to_string())
                    .collect();
                let volatile = code_children(member)
                    .into_iter()
                    .any(|child| child.kind() == "modifiers" && has_word(text(src, child), "volatile"));
                if volatile {
                    found.unstable.extend(names.iter().cloned());
                }
                found.fields.extend(names);
            }
            "enum_constant" => found.fields.push(text(src, required(member, "name")).to_string()),
            "method_declaration" => found.methods.push(text(src, required(member, "name")).to_string()),
            _ => {}
        }
    }
    found
}

/// The scope of a class body inside `outer`: its own fields and methods hide the outer ones of the same name.
pub fn class_scope(src: &str, outer: &ClassScope, qualifier: &str, body: Option<Node>) -> ClassScope {
    let own = body.map(|body| member_names(src, body)).unwrap_or_default();
    let enum_body = body.filter(|body| body.kind() == "enum_body").and_then(|body| {
        code_children(body)
            .into_iter()
            .find(|child| child.kind() == "enum_body_declarations")
    });
    let extra = enum_body.map(|body| member_names(src, body)).unwrap_or_default();
    let declared: HashSet<&String> = own.fields.iter().chain(&extra.fields).collect();
    let mut scope = ClassScope {
        unstable: outer
            .unstable
            .iter()
            .filter(|name| !declared.contains(name))
            .cloned()
            .collect(),
        fields: outer.fields.clone(),
        methods: outer.methods.clone(),
    };
    scope
        .unstable
        .extend(own.unstable.iter().chain(&extra.unstable).cloned());
    for name in own.fields.iter().chain(&extra.fields) {
        scope.fields.insert(name.clone(), format!("{qualifier}#{name}"));
    }
    for name in own.methods.iter().chain(&extra.methods) {
        scope.methods.insert(name.clone(), format!("{qualifier}#{name}()"));
    }
    scope
}

impl Names<'_> {
    pub fn is_unstable(&self, name: &str) -> bool {
        self.scope.unstable.contains(name)
    }

    /// The tree node of a name read in the unit, without its place.
    pub fn name_node(&self, name: &str) -> TreeNode {
        if self.bound.contains(name) {
            return TreeNode {
                kind: "name",
                value: Some(name.to_string()),
                binding: Some("bound"),
                text: Some(name.to_string()),
                ..TreeNode::default()
            };
        }
        let value = self
            .scope
            .fields
            .get(name)
            .or_else(|| self.file.imported.get(name))
            .cloned()
            .unwrap_or_else(|| name.to_string());
        TreeNode {
            kind: "name",
            value: Some(value),
            binding: Some("free"),
            text: Some(name.to_string()),
            unstable: self.is_unstable(name).then_some(true),
            ..TreeNode::default()
        }
    }

    /// The name of the type that `written` spells out with its package, unless it starts at a name of the unit.
    pub fn qualified_type(&self, written: &str) -> Option<String> {
        let name = stripped(written);
        let (path, simple) = name.rsplit_once('.')?;
        let (root, packages) = path.split_once('.')?;
        let is_written = starts_with(root, |first| first.is_ascii_lowercase())
            && starts_with(simple, |first| first.is_ascii_uppercase())
            && packages.split('.').all(|part| {
                starts_with(part, |first| first.is_ascii_lowercase())
                    && !part.contains(|letter: char| letter.is_ascii_uppercase())
            });
        let is_own =
            matches!(root, "this" | "super") || self.bound.contains(root) || self.scope.fields.contains_key(root);
        (is_written && !is_own).then_some(name)
    }

    /// The tree node of a method called without a receiver, without its place.
    pub fn method_node(&self, name: &str) -> TreeNode {
        let called = format!("#{name}()");
        let value = self
            .scope
            .methods
            .get(name)
            .or_else(|| self.file.imported.get(&called))
            .cloned()
            .unwrap_or(called);
        TreeNode {
            kind: "name",
            value: Some(value),
            binding: Some("free"),
            text: Some(name.to_string()),
            ..TreeNode::default()
        }
    }
}
