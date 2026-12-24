//! `HandBuiltBean` (#5055): `new` on a Spring component of this build that relies on the container: injected fields
//! stay null, lifecycle callbacks do not run and proxy annotations do nothing on the copy. Configuration classes,
//! `@Bean` methods, factories, code that hands the object to the bean factory, and a default for a collaborator the class
//! also accepts are left alone.

use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::annotation_names;
use crate::java::types::model::ClassInfo;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, Resolver};
use tree_sitter::Node;

pub const ID: &str = "HandBuiltBean";

const STEREOTYPES: &[&str] = &[
    "org.springframework.stereotype.Component",
    "org.springframework.stereotype.Service",
    "org.springframework.stereotype.Repository",
    "org.springframework.stereotype.Controller",
    "org.springframework.web.bind.annotation.RestController",
];
const INJECTED_FIELDS: &[&str] = &["Autowired", "Inject", "Resource", "Value", "PersistenceContext"];
const APPLIED_METHODS: &[&str] = &[
    "Autowired",
    "PostConstruct",
    "PreDestroy",
    "Transactional",
    "Async",
    "Cacheable",
    "CacheEvict",
    "CachePut",
    "PreAuthorize",
    "PostAuthorize",
    "Secured",
    "Retryable",
    "Scheduled",
    "EventListener",
];
const APPLIED_CLASS: &[&str] = &["Transactional", "Async", "PreAuthorize", "Secured"];
const WIRES_BY_HAND: &[&str] = &["autowireBean", "initializeBean", "AutowireCapableBeanFactory"];
const BUILDING: &[&str] = &["Configuration", "AutoConfiguration", "TestConfiguration"];

pub struct HandBuiltBean;

fn simple(name: &str) -> &str {
    name.rsplit(['.', '$']).next().unwrap_or(name)
}

fn among(annotations: &[String], names: &[&str]) -> Option<String> {
    annotations.iter().map(|name| simple(name)).find(|name| names.contains(name)).map(str::to_string)
}

/// What the container would have done for the class and `new` does not.
fn lost(info: &ClassInfo) -> Option<String> {
    if !info.class_annotations.iter().any(|name| STEREOTYPES.contains(&name.as_str())) {
        return None;
    }
    let field = info.fields.iter().find_map(|field| among(&field.annotations, INJECTED_FIELDS).map(|found| (field, found)));
    if let Some((field, found)) = field {
        return Some(format!("its `@{found}` field `{}` is never set", field.name));
    }
    let method = info.methods.iter().filter(|method| method.name != "<init>").find_map(|method| among(&method.detail.annotations, APPLIED_METHODS).map(|found| (method, found)));
    if let Some((method, found)) = method {
        return Some(format!("`@{found}` on `{}` has no effect", method.name));
    }
    among(&info.class_annotations, APPLIED_CLASS).map(|found| format!("its `@{found}` has no effect"))
}

/// Whether the code around the node builds beans on purpose.
fn builds_beans(file: &SourceFile, node: Node) -> bool {
    let mut current = parent(node);
    while let Some(at) = current {
        if matches!(at.kind(), "method_declaration" | "class_declaration") {
            let annotations = annotation_names(file, at);
            if annotations.iter().any(|name| simple(name) == "Bean" || BUILDING.contains(&simple(name))) {
                return true;
            }
            let name = at.child_by_field_name("name").map(|name| file.text_of(name)).unwrap_or_default();
            if at.kind() == "class_declaration" && name.ends_with("Factory") {
                return true;
            }
        }
        current = parent(at);
    }
    false
}

/// Whether the class around the node takes the type as a parameter, which makes the copy its default.
fn default_of_accepted(file: &SourceFile, node: Node, class: &str) -> bool {
    let mut current = parent(node);
    while let Some(at) = current {
        if at.kind() == "class_body"
            && children(at).iter().filter_map(|member| member.child_by_field_name("parameters")).any(|parameters| {
                children(parameters)
                    .iter()
                    .filter_map(|parameter| parameter.child_by_field_name("type"))
                    .any(|kind| file.text_of(kind).split(|c: char| !c.is_alphanumeric()).any(|word| word == class))
            })
        {
            return true;
        }
        current = parent(at);
    }
    false
}

impl FileRule for HandBuiltBean {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else { return };
        if !super::in_main(project, &file.path) || WIRES_BY_HAND.iter().any(|word| file.text.contains(word)) {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |node| {
            if node.kind() != "object_creation_expression" || children(node).iter().any(|part| part.kind() == "class_body") {
                return;
            }
            let Some(written) = node.child_by_field_name("type") else { return };
            let written = file.text_of(written).split('<').next().unwrap_or_default();
            let Some(name) = resolver.class_name(node, written) else { return };
            if !project.sources.contains_key(&name) || project.sources.get(&name) == Some(&file.path) {
                return;
            }
            let Some(lost) = project.index.get(&name).and_then(lost) else { return };
            if builds_beans(file, node) || default_of_accepted(file, node, simple(&name)) {
                return;
            }
            out.push(Finding {
                file: file.path.clone(),
                line: file.line(node),
                column: file.column(node),
                rule: ID.to_string(),
                message: format!(
                    "`new {}` builds a copy that Spring does not manage, so {lost}. Inject the bean instead.",
                    simple(&name)
                ),
                symbol: None,
                priority: None,
                arguments: None,
                end: None,
            });
        });
    }
}
