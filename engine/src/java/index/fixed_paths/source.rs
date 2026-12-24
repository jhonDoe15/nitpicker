use crate::engine::nodes::sitter::below_root;
use crate::engine::source::{SourceFile, named_children, walk};
use crate::java::index::settle::binary_name;
use std::path::PathBuf;
use tree_sitter::Node;

pub const TYPES: [&str; 5] =
    ["class_declaration", "enum_declaration", "record_declaration", "interface_declaration", "annotation_type_declaration"];
const BUILDERS: [&str; 3] = ["resolve", "get", "of"];

pub struct Source {
    pub file: SourceFile,
}

impl Source {
    pub fn read(path: &str) -> Option<Source> {
        let java = crate::java::Java;
        let file = crate::engine::runner::parse(&PathBuf::from(path), &java)?;
        (!file.tree.root_node().has_error()).then_some(Source { file })
    }

    pub fn root(&self) -> Node<'_> {
        below_root(self.file.tree.root_node(), "program")
    }

    pub fn text(&self, node: Node) -> &str {
        self.file.text_of(node)
    }

    pub fn line(&self, node: Node) -> usize {
        self.file.line(node)
    }

    pub fn nodes(&self, kind: &str) -> Vec<Node<'_>> {
        let mut found = Vec::new();
        walk(self.root(), |node| {
            if node.kind() == kind {
                found.push(node);
            }
        });
        found
    }

    pub fn identifiers<'t>(&self, within: Node<'t>) -> Vec<Node<'t>> {
        let mut found = Vec::new();
        walk(within, |node| {
            if node.kind() == "identifier" {
                found.push(node);
            }
        });
        found
    }

    pub fn owner(&self, member: Node) -> String {
        binary_name(&self.file, member)
    }

    pub fn name<'t>(&'t self, declaration: Node) -> &'t str {
        declaration.child_by_field_name("name").map_or("", |name| self.file.text_of(name))
    }

    pub fn method_around<'t>(&self, node: Node<'t>) -> Option<Node<'t>> {
        let mut at = node.parent();
        while let Some(above) = at {
            match above.kind() {
                "method_declaration" => return Some(above),
                "lambda_expression" | "class_body" | "constructor_declaration" => return None,
                kind if TYPES.contains(&kind) => return None,
                _ => at = above.parent(),
            }
        }
        None
    }

    pub fn parameters(&self, method: Node) -> Vec<Option<&str>> {
        let list = method.child_by_field_name("parameters").map(named_children).unwrap_or_default();
        let taken = list.into_iter().filter(|part| part.kind().ends_with("parameter") && part.kind() != "receiver_parameter");
        taken.map(|part| (part.kind() == "formal_parameter").then(|| self.name(part))).collect()
    }
}

pub fn arguments<'t>(call: Node<'t>) -> Vec<Node<'t>> {
    let list = call.child_by_field_name("arguments").map(named_children).unwrap_or_default();
    list.into_iter().filter(|part| !part.kind().ends_with("comment")).collect()
}

pub fn path_nodes(source: &Source) -> Vec<(Node<'_>, Vec<Node<'_>>)> {
    let calls = source.nodes("method_invocation").into_iter().filter(|call| BUILDERS.contains(&source.name(*call)));
    let made = source.nodes("object_creation_expression").into_iter().filter(|made| {
        made.child_by_field_name("type").is_some_and(|kind| source.text(kind).rsplit('.').next() == Some("File"))
    });
    calls.chain(made).map(|node| (node, arguments(node))).collect()
}
