use crate::context::state::java::openness::written;
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::java::types::expr::Receiver;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::Type;
use crate::java::types::scope::{FileScope, Resolver, enclosing_types};
use std::collections::HashSet;
use tree_sitter::Node;

pub struct Access<'t> {
    pub node: Node<'t>,
    pub name: String,
    pub target: Option<String>,
    pub written: bool,
}

enum Target {
    Field(String),
    Unknown,
    Other,
}

struct Scan<'a> {
    index: &'a TypeIndex,
    file: &'a SourceFile,
    scope: &'a FileScope,
    resolver: Resolver<'a>,
    imported: HashSet<String>,
    any_imported: bool,
}

impl Scan<'_> {
    fn declaring(&self, class: &str, name: &str) -> Option<String> {
        self.index.field(class, name).map(|(info, _)| info.name.clone())
    }

    fn selected(&self, node: Node, name: &str) -> Target {
        let Some(object) = node.child_by_field_name("object") else {
            return Target::Unknown;
        };
        let class = match self.resolver.receiver(object) {
            Some(Receiver::Value(Type::Class(class, _)) | Receiver::Static(class)) => class,
            Some(Receiver::Value(Type::Array(_) | Type::Primitive(_))) => return Target::Other,
            _ => {
                let text: String = self.file.text_of(node).split_whitespace().collect();
                let named = self
                    .resolver
                    .class_name(node, &text)
                    .is_some_and(|class| self.index.has(&class));
                return if named { Target::Other } else { Target::Unknown };
            }
        };
        self.declaring(&class, name).map_or(Target::Unknown, Target::Field)
    }

    fn bare(&self, node: Node, name: &str) -> Target {
        if self
            .resolver
            .binding_from(node, name)
            .is_some_and(|(_, kind)| kind != "field")
        {
            return Target::Other;
        }
        let around = enclosing_types(self.scope, node);
        if let Some(found) = around.iter().find_map(|class| self.declaring(class, name)) {
            return Target::Field(found);
        }
        let unsure =
            self.any_imported || self.imported.contains(name) || around.iter().any(|class| !self.index.complete(class));
        if unsure { Target::Unknown } else { Target::Other }
    }
}

fn reference(node: Node) -> bool {
    let Some(holder) = parent(node) else { return false };
    let is = |field: &str| holder.child_by_field_name(field) == Some(node);
    match holder.kind() {
        "scoped_identifier"
        | "import_declaration"
        | "module_import_declaration"
        | "package_declaration"
        | "labeled_statement" => false,
        "break_statement" | "continue_statement" | "inferred_parameters" | "switch_label" => false,
        "field_access" => !is("field"),
        "method_reference" => holder.named_child(0) == Some(node),
        "element_value_pair" => !is("key"),
        "lambda_expression" => !is("parameters"),
        _ => !is("name"),
    }
}

fn static_imports(file: &SourceFile) -> (HashSet<String>, bool) {
    let (mut names, mut any) = (HashSet::new(), false);
    for import in children(file.tree.root_node())
        .into_iter()
        .filter(|node| node.kind() == "import_declaration")
    {
        let words: Vec<&str> = file.text_of(import).split_whitespace().collect();
        let [_, "static", path @ ..] = words.as_slice() else {
            continue;
        };
        match path.concat().trim_end_matches(';').rsplit('.').next() {
            Some("*") => any = true,
            Some(name) => {
                names.insert(name.to_string());
            }
            None => {}
        }
    }
    (names, any)
}

pub fn of<'t>(index: &TypeIndex, file: &'t SourceFile, scope: &FileScope, fields: &HashSet<String>) -> Vec<Access<'t>> {
    let (imported, any_imported) = static_imports(file);
    let resolver = Resolver::new(index, file, scope);
    let scan = Scan {
        index,
        file,
        scope,
        resolver,
        imported,
        any_imported,
    };
    let mut found = Vec::new();
    walk(file.tree.root_node(), |node| {
        let named = match node.kind() {
            "field_access" => node.child_by_field_name("field"),
            "identifier" => Some(node).filter(|node| reference(*node)),
            _ => None,
        };
        let Some(name) = named.map(|it| file.text_of(it)).filter(|name| fields.contains(*name)) else {
            return;
        };
        let target = match node.kind() {
            "identifier" => scan.bare(node, name),
            _ => scan.selected(node, name),
        };
        let target = match target {
            Target::Field(class) => Some(class),
            Target::Unknown => None,
            Target::Other => return,
        };
        found.push(Access {
            node,
            name: name.to_string(),
            target,
            written: written(file, node),
        });
    });
    found
}
