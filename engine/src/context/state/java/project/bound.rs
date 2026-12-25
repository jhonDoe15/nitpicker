use crate::engine::source::{SourceFile, named_children, parent, walk};
use crate::java::helpers::annotation_names;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use crate::java::types::serialized;
use std::collections::HashSet;
use tree_sitter::Node;

const PLAIN: &[&str] = &[
    "Override",
    "Deprecated",
    "SuppressWarnings",
    "SafeVarargs",
    "Nullable",
    "NonNull",
    "Nonnull",
    "Test",
    "BeforeEach",
    "AfterEach",
    "BeforeAll",
    "AfterAll",
    "Transactional",
    "VisibleForTesting",
    "FunctionalInterface",
];
const BINDERS: &[&str] = &[
    "com.fasterxml.jackson.",
    "com.google.gson.",
    "com.squareup.moshi.",
    "com.alibaba.fastjson",
    "com.thoughtworks.xstream.",
    "org.springframework.",
    "org.hibernate.",
    "org.mapstruct.",
    "org.modelmapper.",
    "org.apache.commons.beanutils.",
    "org.yaml.",
    "org.bson.",
    "org.mongodb.",
    "org.jooq.",
    "org.apache.ibatis.",
    "io.micronaut.",
    "io.quarkus.",
    "jakarta.",
    "javax.json.",
    "javax.ws.",
    "javax.xml.bind.",
    "javax.persistence.",
];
const TOKENS: &[&str] = &[
    "TypeReference",
    "TypeToken",
    "ParameterizedTypeReference",
    "GenericType",
];

fn marked(file: &SourceFile, declaration: Node) -> bool {
    let plain = |name: &&str| PLAIN.contains(&name.rsplit('.').next().unwrap_or(name));
    !annotation_names(file, declaration).iter().all(plain)
}

fn mapper(file: &SourceFile, method: Node) -> bool {
    let holder = parent(method).and_then(parent);
    holder.is_some_and(|holder| {
        annotation_names(file, holder)
            .iter()
            .any(|name| name.ends_with("Mapper"))
    })
}

fn entry_types<'t>(file: &SourceFile, method: Node<'t>) -> Vec<Node<'t>> {
    let parameters = method
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    let whole = marked(file, method) || mapper(file, method);
    let taken = parameters
        .into_iter()
        .filter(|parameter| whole || marked(file, *parameter));
    let mut found: Vec<Node> = taken
        .filter_map(|parameter| parameter.child_by_field_name("type"))
        .collect();
    found.extend(method.child_by_field_name("type").filter(|_| whole));
    found
}

fn logged(file: &SourceFile, literal: Node) -> bool {
    let call = parent(literal).and_then(parent);
    let name = call.and_then(|call| call.child_by_field_name("name"));
    name.is_some_and(|name| matches!(file.text_of(name), "getLogger" | "getLog"))
}

fn handed(literal: Node) -> bool {
    parent(literal).is_some_and(|holder| {
        matches!(
            holder.kind(),
            "argument_list" | "variable_declarator" | "array_initializer" | "return_statement"
        )
    })
}

fn seeds(project: &JavaProject, file: &SourceFile, scope: &FileScope, binds: bool) -> Vec<String> {
    let resolver = Resolver::new(&project.index, file, scope);
    let mut written = Vec::new();
    let mut found = HashSet::new();
    walk(file.tree.root_node(), |node| match node.kind() {
        "method_declaration" => written.extend(entry_types(file, node)),
        "class_literal" if binds && handed(node) && !logged(file, node) => written.extend(node.named_child(0)),
        "object_creation_expression" => {
            let kind = node.child_by_field_name("type");
            let token = kind.is_some_and(|kind| TOKENS.iter().any(|token| file.text_of(kind).contains(token)));
            written.extend(kind.filter(|_| token));
        }
        "method_invocation" => serialized::mapper_call(&resolver, node, &mut found),
        _ => {}
    });
    for kind in written.into_iter().filter_map(|node| resolver.type_node(node)) {
        serialized::add(&kind, &mut found);
    }
    found.into_iter().collect()
}

pub fn classes(project: &JavaProject, units: &[(&SourceFile, &FileScope)]) -> HashSet<String> {
    let binds = units
        .iter()
        .any(|(file, _)| BINDERS.iter().any(|binder| file.text.contains(binder)));
    let mut found = HashSet::new();
    for (file, scope) in units {
        found.extend(seeds(project, file, scope, binds));
    }
    let mut pending: Vec<String> = found.iter().cloned().collect();
    while let Some(name) = pending.pop() {
        for next in serialized::held(&project.index, &name) {
            if found.insert(next.clone()) {
                pending.push(next);
            }
        }
    }
    found
}
