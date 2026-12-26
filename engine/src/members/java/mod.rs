mod chains;
mod declared;
mod sealed;

use super::model::{ClosedSet, Field, Import, Names, Read, Switch, last};
use crate::engine::source::{ParentTable, Up, named_children};
use crate::typescript::lines::LineTable;
use declared::{declarators, over, typed};
use tree_sitter::{Node, Parser};

fn children(node: Node) -> Vec<Node> {
    named_children(node)
        .into_iter()
        .filter(|child| !child.is_extra())
        .collect()
}

/// The method, constructor or lambda around a node, else the whole file.
fn function_around(node: Node) -> Node {
    let mut around = node;
    while let Some(parent) = around.up() {
        around = parent;
        if matches!(
            parent.kind(),
            "method_declaration" | "constructor_declaration" | "lambda_expression"
        ) {
            break;
        }
    }
    around
}

pub struct Source<'a> {
    text: &'a str,
    file: &'a str,
}

const TYPES: [&str; 4] = [
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
];

impl<'a> Source<'a> {
    pub fn of(&self, node: Node) -> &'a str {
        &self.text[node.byte_range()]
    }

    /// The name of a type, after those of the types around it: `Outer.Status`.
    fn path(&self, declaration: Node) -> Option<String> {
        let mut path = self.of(declaration.child_by_field_name("name")?).to_string();
        let mut around = declaration.up();
        while let Some(node) = around {
            if TYPES.contains(&node.kind())
                && let Some(name) = node.child_by_field_name("name")
            {
                path = format!("{}.{path}", self.of(name));
            }
            around = node.up();
        }
        Some(path)
    }

    fn constants(&self, declaration: Node) -> Option<ClosedSet> {
        let members = children(declaration.child_by_field_name("body")?)
            .into_iter()
            .filter(|part| part.kind() == "enum_constant")
            .filter_map(|part| Some(self.of(part.child_by_field_name("name")?).to_string()))
            .collect();
        let (name, file) = (self.path(declaration)?, self.file.to_string());
        Some(ClosedSet {
            name,
            members,
            file,
            qualified: false,
            tag: None,
        })
    }

    /// The fields, record components and methods without parameters of a type.
    fn fields(&self, declaration: Node, owner: &str) -> Vec<Field> {
        let mut found = Vec::new();
        let mut add = |name: Node, declared: Node| {
            let (name, file) = (self.of(name).to_string(), self.file.to_string());
            found.push(Field {
                owner: owner.to_string(),
                name,
                over: typed(self, declared),
                file,
            });
        };
        let components = declaration.child_by_field_name("parameters").map_or_default(children);
        let body = declaration.child_by_field_name("body").map_or_default(children);
        let inner = body
            .iter()
            .filter(|part| part.kind() == "enum_body_declarations")
            .flat_map(|part| children(*part));
        for part in components.into_iter().chain(inner).chain(body.iter().copied()) {
            match part.kind() {
                "field_declaration" => declarators(part).into_iter().for_each(|(name, _)| add(name, part)),
                "method_declaration" => {
                    let bare = part
                        .child_by_field_name("parameters")
                        .is_some_and(|all| children(all).is_empty());
                    part.child_by_field_name("name")
                        .filter(|_| bare)
                        .into_iter()
                        .for_each(|name| add(name, part));
                }
                "formal_parameter" => part
                    .child_by_field_name("name")
                    .into_iter()
                    .for_each(|name| add(name, part)),
                _ => {}
            }
        }
        found
    }

    /// The type that a `case Circle circle` label asks for.
    fn pattern(&self, label: Node) -> Option<String> {
        let kind = if label.kind() == "pattern" {
            children(label).into_iter().next()?
        } else {
            label
        };
        let written = children(kind)
            .into_iter()
            .next()
            .filter(|_| matches!(kind.kind(), "type_pattern" | "record_pattern"))?;
        Some(last(self.of(written).split('<').next()?).to_string())
    }

    fn switch(&self, lines: &LineTable, node: Node) -> Option<Switch> {
        let mut found = Switch {
            file: self.file.to_string(),
            ..Switch::default()
        };
        let condition = node.child_by_field_name("condition")?;
        found.value = self.of(condition).trim_matches(['(', ')']).to_string();
        found.over = over(self, condition, 0);
        let mut has_default = false;
        for arm in children(node.child_by_field_name("body")?) {
            let parts = children(arm);
            let named_before = found.named.len();
            let labels: Vec<Node> = parts
                .iter()
                .copied()
                .filter(|part| part.kind() == "switch_label")
                .collect();
            let mut is_default = false;
            for label in &labels {
                is_default |= self.label(*label, &mut found.named)?;
            }
            if is_default {
                has_default = true;
                found.is_shared = found.named.len() > named_before;
                found.line = arm.start_position().row + 1;
                found.column = lines.column_utf16(self.text, arm.start_byte() as u32) as usize + 1;
                let body = parts.iter().filter(|part| part.kind() != "switch_label");
                found.fallback = body.map(|part| self.of(*part)).collect::<Vec<_>>().join(" ");
            }
        }
        found.around = self.of(function_around(node)).to_string();
        let statement = node
            .up()
            .filter(|parent| parent.kind() == "expression_statement")
            .unwrap_or(node);
        found.after = statement
            .next_named_sibling()
            .map_or_default(|next| self.of(next).to_string());
        has_default.then_some(found)
    }

    /// Adds the names a label lists, unless a guard narrows them, and says whether it is the default; none for a
    /// label with something else than a name.
    fn label(&self, label: Node, named: &mut Vec<String>) -> Option<bool> {
        let whole = self.of(label).trim_end();
        let is_default = whole.starts_with("default") || whole.ends_with("default");
        let listed = children(label);
        if listed.iter().any(|value| value.kind() == "guard") {
            return Some(is_default);
        }
        for value in listed {
            match value.kind() {
                "identifier" => named.push(self.of(value).to_string()),
                "field_access" => named.push(last(self.of(value)).to_string()),
                "null_literal" => {}
                "pattern" | "type_pattern" | "record_pattern" => named.push(self.pattern(value)?),
                _ => return None,
            }
        }
        Some(is_default)
    }
}

fn names(source: &Source, root: Node) -> Names {
    let mut names = Names::default();
    for part in children(root) {
        let path = children(part)
            .into_iter()
            .find(|child| child.kind().ends_with("identifier"));
        let Some(path) = path.map(|path| source.of(path).to_string()) else {
            continue;
        };
        match part.kind() {
            "package_declaration" => names.package = path,
            "import_declaration" if source.of(part).contains('*') => names.wildcards.push(path),
            "import_declaration" => {
                let name = last(&path).to_string();
                names.imports.insert(name.clone(), Import { source: path, name });
            }
            _ => {}
        }
    }
    names
}

pub fn read(file: &str, text: &str) -> Option<Read> {
    let mut parser = Parser::new();
    parser.set_language(&tree_sitter_java::LANGUAGE.into()).ok()?;
    let tree = parser.parse(text, None)?;
    let root = tree.root_node();
    let _parents = ParentTable::of(root);
    let (source, lines) = (Source { text, file }, LineTable::of(text));
    let mut names = names(&source, root);
    let (mut read, mut open) = (Read::default(), vec![root]);
    while let Some(node) = open.pop() {
        match node.kind() {
            kind if TYPES.contains(&kind) => {
                read.sets
                    .extend(source.constants(node).filter(|_| kind == "enum_declaration"));
                read.sets.extend(sealed::set(&source, node, root));
                if let Some(path) = source.path(node) {
                    read.fields.extend(source.fields(node, &path));
                    names.types.insert(path);
                }
            }
            "switch_expression" | "switch_statement" => read.switches.extend(source.switch(&lines, node)),
            _ => {}
        }
        chains::of(&source, &lines, node, &mut read.switches);
        open.extend(children(node));
    }
    read.names.insert(file.to_string(), names);
    Some(read)
}
