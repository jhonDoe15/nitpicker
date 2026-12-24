//! `ServiceConstraintsNotValidated` (#5012): Spring validates the arguments of a bean's methods only when the bean is
//! `@Validated`, so constraints on a service's parameters without it are never checked.
use super::{constraint, names, validated};
use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, named_children, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::{annotation_names, has_modifier, report};
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, class_at};
use crate::java::wiring::in_main;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tree_sitter::Node;

pub const ID: &str = "ServiceConstraintsNotValidated";

/// How the name of a call that checks a value starts, and the receivers whose calls do.
const CHECKING: [&str; 5] = ["require", "assert", "validate", "verify", "check"];
const CHECKERS: [&str; 3] = ["Validator", "Assert", "Preconditions"];
/// Entry points that a framework validates without `@Validated`: JAX-RS, Spring Shell and Vaadin Hilla.
const OWN_ENTRY_POINTS: [&str; 5] = [
    ".ws.rs.",
    "org.springframework.shell",
    "BrowserCallable",
    "hilla",
    "DubboService",
];
const VALID: [&str; 2] = ["jakarta.validation.Valid", "javax.validation.Valid"];
const BEANS: [&str; 3] = [
    "org.springframework.stereotype.Service",
    "org.springframework.stereotype.Component",
    "org.springframework.stereotype.Repository",
];
/// What a build that validates method arguments its own way writes.
const OWN_VALIDATION: [&str; 5] = [
    "MethodValidationInterceptor",
    "setValidatedAnnotationType",
    "extends MethodValidationPostProcessor",
    "ExecutableValidator",
    "forExecutables",
];

#[derive(Default)]
pub struct ServiceConstraintsNotValidated {
    pending: Mutex<Vec<Finding>>,
    own_validation: AtomicBool,
}

/// The first parameter of the class's own callable methods that asks for validation, with the constraint's name. A lone
/// `@NotNull` is often written as documentation, so it counts only next to `@Valid`.
fn constrained<'t>(file: &SourceFile, scope: &FileScope, class: Node<'t>) -> Option<(Node<'t>, String, String)> {
    let body = class.child_by_field_name("body")?;
    let methods = named_children(body).into_iter().filter(|member| {
        let callable = !has_modifier(*member, "private") && !has_modifier(*member, "static");
        member.kind() == "method_declaration" && callable && !annotation_names(file, *member).contains(&"Override")
    });
    for method in methods {
        let parameters = method
            .child_by_field_name("parameters")
            .map(named_children)
            .unwrap_or_default();
        for parameter in parameters {
            let written = annotation_names(file, parameter);
            let cascaded = written
                .iter()
                .any(|name| VALID.iter().any(|full| names(scope, name, full)));
            let found = written
                .into_iter()
                .filter_map(|written| constraint(scope, written).map(|(simple, _)| simple.to_string()))
                .find(|found| cascaded || found != "NotNull");
            let name = parameter.child_by_field_name("name");
            let name = name.filter(|name| !checked_by_hand(file, method, file.text_of(*name)));
            if let (Some(found), Some(name)) = (found, name) {
                let method = method.child_by_field_name("name").map_or("", |name| file.text_of(name));
                return Some((name, found, method.to_string()));
            }
        }
    }
    None
}

/// Whether the method looks at the value itself: in a condition, or in a call that checks it.
fn checked_by_hand(file: &SourceFile, method: Node, parameter: &str) -> bool {
    let Some(body) = method.child_by_field_name("body") else {
        return false;
    };
    let mut checked = false;
    walk(body, |node| {
        if node.kind() != "identifier" || file.text_of(node) != parameter {
            return;
        }
        let mut current = node;
        while let Some(parent) = current.parent().filter(|_| current != body) {
            let tested = matches!(parent.kind(), "if_statement" | "ternary_expression");
            let condition = tested && parent.child_by_field_name("condition") == Some(current);
            let call = parent.kind() == "method_invocation" && checking(file, parent);
            checked |= condition || call;
            current = parent;
        }
    });
    checked
}

fn checking(file: &SourceFile, call: Node) -> bool {
    let name = call.child_by_field_name("name").map_or("", |name| file.text_of(name));
    let receiver = call
        .child_by_field_name("object")
        .map_or("", |object| file.text_of(object));
    let receiver = receiver.rsplit('.').next().unwrap_or(receiver);
    let starts = CHECKING
        .iter()
        .any(|word| name.starts_with(word) && !name.starts_with("checkout"));
    starts || CHECKERS.iter().any(|checker| receiver.ends_with(checker))
}

impl FileRule for ServiceConstraintsNotValidated {
    fn id(&self) -> &'static str {
        ID
    }
    fn needs_project(&self) -> bool {
        true
    }
    fn check(&self, _file: &SourceFile, _out: &mut Vec<Finding>) {}
    fn check_in(&self, file: &SourceFile, project: &Project, _out: &mut Vec<Finding>) {
        let Some(project) = project.downcast_ref::<JavaProject>() else {
            return;
        };
        if !in_main(project, &file.path) {
            return;
        }
        if OWN_VALIDATION.iter().any(|name| file.text.contains(name)) {
            self.own_validation.store(true, Ordering::Relaxed);
        }
        let own_entry =
            file.text.contains(".validate(") || OWN_ENTRY_POINTS.iter().any(|name| file.text.contains(name));
        if !file.text.contains("org.springframework.stereotype") || own_entry {
            return;
        }
        let scope = FileScope::of(file);
        let mut found = Vec::new();
        walk(file.tree.root_node(), |node| {
            if node.kind() != "class_declaration" || has_modifier(node, "abstract") {
                return;
            }
            let annotations = annotation_names(file, node);
            let bean = annotations
                .iter()
                .any(|name| BEANS.iter().any(|full| names(&scope, name, full)));
            let checked = annotations
                .iter()
                .any(|name| name.ends_with("Controller") || name.ends_with("Path"));
            if !bean || checked || validated(&project.index, &scope, &annotations, class_at(&scope, node, node)) {
                return;
            }
            let (Some(class), Some((parameter, constraint, method))) =
                (node.child_by_field_name("name"), constrained(file, &scope, node))
            else {
                return;
            };
            let message = format!(
                "`@{constraint}` on `{}` of `{method}` is never checked: Spring validates method arguments only for a \
                 bean that is `@Validated`. Add `@Validated` to `{}`.",
                file.text_of(parameter),
                file.text_of(class)
            );
            report(&mut found, file, parameter, ID, message);
        });
        if let Ok(mut pending) = self.pending.lock() {
            pending.append(&mut found);
        }
    }
    fn finish(&self, _project: &Project, out: &mut Vec<Finding>) {
        let silenced = self.own_validation.swap(false, Ordering::Relaxed);
        let Ok(mut pending) = self.pending.lock() else { return };
        if silenced {
            pending.clear();
        }
        out.append(&mut pending);
    }
}
