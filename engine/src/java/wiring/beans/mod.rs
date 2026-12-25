//! `HandBuiltBean` (#5055): `new` on a Spring component of this build that relies on the container: injected fields
//! stay null, lifecycle callbacks do not run and proxy annotations do nothing on the copy. Configuration classes,
//! `@Bean` methods, factories, code that hands the object to the bean factory, and a default for a collaborator the class
//! also accepts are left alone.

use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, children, parent, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::annotation_names;
use crate::java::types::index::TypeIndex;
use crate::java::types::model::{ClassInfo, flag};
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
/// `@Value` is not listed: whether the field has a default of its own is not known.
const INJECTED_FIELDS: &[&str] = &["Autowired", "Inject", "Resource", "PersistenceContext"];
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
];
const APPLIED_CLASS: &[&str] = &[
    "Transactional",
    "Async",
    "Cacheable",
    "PreAuthorize",
    "PostAuthorize",
    "Secured",
    "Retryable",
];
const WIRES_BY_HAND: &[&str] = &[
    "autowireBean",
    "initializeBean",
    "AutowireCapableBeanFactory",
    "registerBean",
    "genericBeanDefinition",
];
const BUILDING: &[&str] = &["Configuration", "AutoConfiguration", "TestConfiguration"];

pub struct HandBuiltBean;

fn simple(name: &str) -> &str {
    name.rsplit(['.', '$']).next().unwrap_or(name)
}

fn among(annotations: &[String], names: &[&str]) -> Option<String> {
    annotations
        .iter()
        .map(|name| simple(name))
        .find(|name| names.contains(name))
        .map(str::to_string)
}

/// The class and its superclasses, as far as the index knows them.
fn line<'i>(index: &'i TypeIndex, name: &str) -> Vec<&'i ClassInfo> {
    std::iter::successors(index.get(name), |info| {
        info.superclass.as_deref().and_then(|parent| index.get(parent))
    })
    .take(8)
    .collect()
}

/// Whether the class can get the value from whoever constructs it.
fn passed(classes: &[&ClassInfo], kind: &str) -> bool {
    classes.iter().flat_map(|info| &info.methods).any(|method| {
        (method.name == "<init>" || method.name.starts_with("set"))
            && method.parameters.iter().any(|given| given.name() == kind)
    })
}

/// Whether the file that builds the object also fills the member by hand.
fn filled(file: &SourceFile, node: Node, member: &str) -> bool {
    let holder = parent(node).and_then(|up| match up.kind() {
        "variable_declarator" => up.child_by_field_name("name"),
        "assignment_expression" => up.child_by_field_name("left"),
        _ => None,
    });
    let Some(holder) = holder.map(|holder| file.text_of(holder)) else {
        return false;
    };
    let mut chars = member.chars();
    let setter = chars
        .next()
        .map(|first| format!("set{}{}", first.to_ascii_uppercase(), chars.as_str()))
        .unwrap_or_default();
    [format!("{holder}.{member}"), format!("{holder}.{setter}(")]
        .iter()
        .any(|used| file.text.contains(used.as_str()))
}

/// What the container would have done for the class and `new` does not.
fn lost(file: &SourceFile, node: Node, classes: &[&ClassInfo]) -> Option<String> {
    let own = classes.first()?;
    if !own
        .class_annotations
        .iter()
        .any(|name| STEREOTYPES.contains(&name.as_str()))
        || own.class_annotations.iter().any(|name| simple(name) == "Configurable")
    {
        return None;
    }
    let field = classes.iter().flat_map(|info| &info.fields).find_map(|field| {
        let found = among(&field.annotations, INJECTED_FIELDS)?;
        let by_hand =
            field.flags & flag::STATIC != 0 || passed(classes, &field.kind.name()) || filled(file, node, &field.name);
        (!by_hand).then_some((field, found))
    });
    if let Some((field, found)) = field {
        return Some(format!("its `@{found}` field `{}` is never set", field.name));
    }
    let method = classes
        .iter()
        .flat_map(|info| &info.methods)
        .filter(|method| method.name != "<init>")
        .find_map(|method| {
            let found = among(&method.detail.annotations, APPLIED_METHODS)?;
            let constructed = found == "Autowired"
                && method.parameters.iter().all(|given| {
                    own.methods.iter().any(|ctor| {
                        ctor.name == "<init>" && ctor.parameters.iter().any(|taken| taken.name() == given.name())
                    })
                });
            (!constructed && !filled(file, node, &method.name)).then_some((method, found))
        });
    if let Some((method, found)) = method {
        return Some(format!("`@{found}` on `{}` has no effect", method.name));
    }
    among(&own.class_annotations, APPLIED_CLASS).map(|found| format!("its `@{found}` has no effect"))
}

/// Whether the code around the node builds beans on purpose.
fn builds_beans(file: &SourceFile, node: Node) -> bool {
    let mut current = parent(node);
    while let Some(at) = current {
        if matches!(at.kind(), "method_declaration" | "class_declaration") {
            let annotations = annotation_names(file, at);
            if annotations
                .iter()
                .any(|name| simple(name) == "Bean" || BUILDING.contains(&simple(name)))
            {
                return true;
            }
            let name = at
                .child_by_field_name("name")
                .map(|name| file.text_of(name))
                .unwrap_or_default();
            let factory_bean = ["interfaces", "superclass"]
                .iter()
                .filter_map(|part| at.child_by_field_name(part))
                .any(|part| file.text_of(part).contains("FactoryBean"));
            if at.kind() == "class_declaration" && (name.ends_with("Factory") || factory_bean) {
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
            && children(at)
                .iter()
                .filter_map(|member| member.child_by_field_name("parameters"))
                .any(|parameters| {
                    children(parameters)
                        .iter()
                        .filter_map(|parameter| parameter.child_by_field_name("type"))
                        .any(|kind| {
                            file.text_of(kind)
                                .split(|c: char| !c.is_alphanumeric())
                                .any(|word| word == class)
                        })
                })
        {
            return true;
        }
        current = parent(at);
    }
    false
}

/// The component that `node` copies with `new`, and what the copy loses.
fn copy(file: &SourceFile, project: &JavaProject, resolver: &Resolver, node: Node) -> Option<(String, String)> {
    if node.kind() != "object_creation_expression" || children(node).iter().any(|part| part.kind() == "class_body") {
        return None;
    }
    let written = file
        .text_of(node.child_by_field_name("type")?)
        .split('<')
        .next()
        .unwrap_or_default();
    let name = resolver.class_name(node, written)?;
    if !project.sources.contains_key(&name) || project.sources.get(&name) == Some(&file.path) {
        return None;
    }
    let lost = lost(file, node, &line(&project.index, &name))?;
    (!builds_beans(file, node) && !default_of_accepted(file, node, simple(&name))).then_some((name, lost))
}

/// Whether `HandBuiltBean` reports the node.
pub(super) fn reports(file: &SourceFile, project: &JavaProject, resolver: &Resolver, node: Node) -> bool {
    !WIRES_BY_HAND.iter().any(|word| file.text.contains(word)) && copy(file, project, resolver, node).is_some()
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
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if !super::in_main(project, &file.path) || WIRES_BY_HAND.iter().any(|word| file.text.contains(word)) {
            return;
        }
        let scope = FileScope::of(file);
        let resolver = Resolver::new(&project.index, file, &scope);
        walk(file.tree.root_node(), |node| {
            let Some((name, lost)) = copy(file, project, &resolver, node) else {
                return;
            };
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
