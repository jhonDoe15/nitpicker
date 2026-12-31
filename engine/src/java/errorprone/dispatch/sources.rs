use crate::engine::source::{named_children, walk};
use std::collections::{BTreeSet, HashMap};
use tree_sitter::{Node, Parser, Tree};

pub type Kinds = Option<BTreeSet<String>>;

struct File {
    text: String,
    tree: Tree,
}

pub struct Sources {
    files: Vec<File>,
}

#[derive(Clone, Copy)]
pub struct Function<'s> {
    pub text: &'s str,
    pub node: Node<'s>,
}

pub struct Index<'s> {
    pub functions: HashMap<&'s str, Vec<Function<'s>>>,
    pub constants: HashMap<&'s str, BTreeSet<String>>,
}

impl Sources {
    pub fn read(folder: &std::path::Path) -> Sources {
        let mut parser = Parser::new();
        parser
            .set_language(&tree_sitter_rust::LANGUAGE.into())
            .expect("the Rust grammar");
        let mut paths = vec![folder.to_path_buf()];
        let mut files = Vec::new();
        while let Some(path) = paths.pop() {
            if path.is_dir() {
                paths.extend(
                    std::fs::read_dir(path)
                        .expect("the sources")
                        .map(|entry| entry.expect("an entry").path()),
                );
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                let text = std::fs::read_to_string(&path).expect("a source file");
                let tree = parser.parse(&text, None).expect("a tree");
                files.push(File { text, tree });
            }
        }
        Sources { files }
    }

    pub fn index(&self) -> Index<'_> {
        let mut index = Index {
            functions: HashMap::new(),
            constants: HashMap::new(),
        };
        for file in &self.files {
            walk(file.tree.root_node(), |node| {
                let Some(name) = node
                    .child_by_field_name("name")
                    .map(|name| &file.text[name.byte_range()])
                else {
                    return;
                };
                match node.kind() {
                    "function_item" if !is_method(node) => index
                        .functions
                        .entry(name)
                        .or_default()
                        .push(Function { text: &file.text, node }),
                    "const_item" => {
                        if let Some(strings) = node
                            .child_by_field_name("value")
                            .and_then(|value| strings(&file.text, value))
                        {
                            index.constants.entry(name).or_default().extend(strings);
                        }
                    }
                    _ => {}
                }
            });
        }
        index
    }
}

fn strings(text: &str, value: Node) -> Option<BTreeSet<String>> {
    let list = if value.kind() == "reference_expression" {
        value.child_by_field_name("value")?
    } else {
        value
    };
    if list.kind() != "array_expression" {
        return None;
    }
    let items = named_children(list)
        .into_iter()
        .filter(|item| !item.kind().ends_with("comment"));
    items
        .map(|item| (item.kind() == "string_literal").then(|| text[item.byte_range()].trim_matches('"').to_string()))
        .collect()
}

/// Whether a function takes `self`: a check names a free function, so a method of the same name is not it.
fn is_method(function: Node) -> bool {
    function.child_by_field_name("parameters").is_some_and(|parameters| {
        named_children(parameters)
            .iter()
            .any(|part| part.kind() == "self_parameter")
    })
}
