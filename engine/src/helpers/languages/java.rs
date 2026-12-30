use super::Listing;
use crate::engine::source::{named_children, walk};
use crate::helpers::{Declared, Source, Traits, Visibility};
use crate::java::helpers::has_modifier;
use std::collections::HashMap;
use tree_sitter::Node;

const IDENTITY: &[&str] = &["equals", "hashCode", "toString", "compareTo"];
const QUIET: &[&str] = &[
    "Nullable",
    "NotNull",
    "NonNull",
    "Nonnull",
    "SuppressWarnings",
    "Deprecated",
    "SafeVarargs",
];
const HOLDERS: &[&str] = &[
    "class_declaration",
    "interface_declaration",
    "enum_declaration",
    "record_declaration",
];

struct File<'t> {
    text: &'t str,
    name: &'t str,
}

impl<'t> File<'t> {
    fn of(&self, node: Node) -> &'t str {
        &self.text[node.byte_range()]
    }

    /// Reads what the names of the file stand for, and gives its methods.
    fn names<'n>(&self, root: Node<'n>, source: &mut Source) -> Vec<Node<'n>> {
        let (mut methods, mut types) = (Vec::new(), Vec::new());
        walk(root, |node| match node.kind() {
            "package_declaration" => {
                let written = named_children(node).into_iter().last().map(|part| self.of(part));
                source.space = written.unwrap_or_default().split_whitespace().collect();
            }
            "import_declaration" => self.import(node, source),
            "method_declaration" => methods.push(node),
            kind if HOLDERS.contains(&kind) => types.push(node),
            _ => {}
        });
        for declared in types {
            let Some(simple) = declared.child_by_field_name("name").map(|found| self.of(found)) else {
                continue;
            };
            let (owner, ..) = self.holder(declared);
            let path = [source.space.as_str(), owner.as_str(), simple];
            let full: Vec<&str> = path.into_iter().filter(|part| !part.is_empty()).collect();
            source.origins.insert(simple.to_string(), full.join("."));
        }
        methods
    }

    fn import(&self, node: Node, source: &mut Source) {
        let full = self.of(node).trim_start_matches("import").trim_end_matches(';').trim();
        let full = full.strip_prefix("static ").unwrap_or(full).trim();
        match full.rsplit_once('.') {
            Some((package, "*")) => source.unresolved |= !package.starts_with("java."),
            Some((_, simple)) => {
                source.origins.insert(simple.to_string(), full.to_string());
                source.imports.insert(full.to_string());
            }
            None => {}
        }
    }

    fn holder(&self, node: Node) -> (String, bool, bool, bool) {
        let (mut names, mut public, mut interface, mut hidden) = (Vec::new(), true, false, false);
        let mut at = crate::engine::source::parent(node);
        while let Some(parent) = at {
            if HOLDERS.contains(&parent.kind()) {
                if names.is_empty() {
                    interface = parent.kind() == "interface_declaration";
                }
                public &= has_modifier(parent, "public");
                hidden |= has_modifier(parent, "private");
                names.extend(parent.child_by_field_name("name").map(|name| self.of(name)));
            }
            at = crate::engine::source::parent(parent);
        }
        names.reverse();
        (names.join("."), public, interface, hidden)
    }

    fn annotated(&self, node: Node) -> bool {
        named_children(node)
            .into_iter()
            .filter(|child| child.kind() == "modifiers")
            .flat_map(named_children)
            .filter(|part| matches!(part.kind(), "annotation" | "marker_annotation"))
            .filter_map(|part| part.child_by_field_name("name"))
            .any(|name| !QUIET.contains(&self.of(name).rsplit('.').next().unwrap_or_default()))
    }

    fn declared(&self, method: Node, unit: String, package: &str) -> Option<Declared> {
        let name = self.of(method.child_by_field_name("name")?).to_string();
        let (owner, open, interface, hidden) = self.holder(method);
        let private = hidden || has_modifier(method, "private");
        let visibility = if private {
            Visibility::File
        } else if open && (has_modifier(method, "public") || interface) {
            Visibility::Public
        } else {
            Visibility::Package
        };
        let test = test_file(self.name);
        let throws = named_children(method)
            .into_iter()
            .find(|child| child.kind() == "throws");
        let generics = method.child_by_field_name("type_parameters");
        let extra = [generics, throws]
            .into_iter()
            .flatten()
            .map(|part| self.of(part))
            .collect::<Vec<_>>()
            .join(" ");
        let traits = Traits {
            test,
            generated: self.text.contains("@Generated") || self.name.contains("/generated"),
            generic: method.child_by_field_name("type_parameters").is_some(),
            instance: !has_modifier(method, "static"),
            identity: IDENTITY.contains(&name.as_str()),
            wired: self.annotated(method),
            ..Traits::default()
        };
        let line = method.start_position().row as u32 + 1;
        let owner = if package.is_empty() {
            owner
        } else {
            format!("{package}.{owner}")
        };
        Some(Declared {
            unit,
            line,
            name,
            visibility,
            exported_as: Vec::new(),
            owner: Some(owner),
            traits,
            extra,
        })
    }
}

fn test_file(name: &str) -> bool {
    name.contains("src/test/") || name.ends_with("Test.java")
}

pub fn read(_: &Listing, name: &str, text: &str) -> Result<Source, String> {
    let units = crate::java::reuse::parse_units(text, name)?;
    let mut parser = tree_sitter::Parser::new();
    parser
        .set_language(&tree_sitter_java::LANGUAGE.into())
        .map_err(|problem| problem.to_string())?;
    let tree = parser.parse(text, None).ok_or("the parser gave no tree")?;
    if tree.root_node().has_error() {
        return Err("syntax error".to_string());
    }
    let file = File { text, name };
    let mut source = Source {
        file: name.to_string(),
        text: text.to_string(),
        language: "java",
        test: test_file(name),
        ..Source::default()
    };
    let methods = file.names(tree.root_node(), &mut source);
    let starts: HashMap<u32, Node> = methods
        .into_iter()
        .map(|method| (method.start_position().row as u32 + 1, method))
        .collect();
    for unit in units {
        let found = unit.start.and_then(|start| starts.get(&start));
        match found.and_then(|method| file.declared(*method, unit.name.clone(), &source.space)) {
            Some(declared) => source.units.push((unit.into(), declared)),
            None => source.others.push(unit.into()),
        }
    }
    Ok(source)
}

pub fn link(sources: &mut [Source]) {
    let mut types: HashMap<(String, String), String> = HashMap::new();
    for source in sources.iter() {
        let simple = source
            .file
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .trim_end_matches(".java");
        types.insert(
            (source.space.clone(), simple.to_string()),
            format!("{}.{simple}", source.space),
        );
    }
    for source in sources.iter_mut() {
        for ((space, simple), full) in &types {
            if *space == source.space {
                source.origins.entry(simple.clone()).or_insert_with(|| full.clone());
            }
        }
    }
}
