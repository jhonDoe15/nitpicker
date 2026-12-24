//! `ServiceConstraintsNotValidated` (#5012): Spring validates the arguments of a bean's methods only when the bean is
//! `@Validated`, so constraints on a service's parameters without it are never checked.
use super::{VALIDATED, constraint, names, validated};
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

/// Calls and receivers by which a method checks a value itself.
const CHECKING: [&str; 9] = [
    "require", "check", "assert", "valid", "verify", "notnull", "notempty", "notblank", "hastext",
];
const CHECKERS: [&str; 4] = ["Validator", "Assert", "Preconditions", "Objects"];
const VALID: [&str; 2] = ["jakarta.validation.Valid", "javax.validation.Valid"];
const BEANS: [&str; 3] = [
    "org.springframework.stereotype.Service",
    "org.springframework.stereotype.Component",
    "org.springframework.stereotype.Repository",
];
/// What a build that validates method arguments its own way writes.
const OWN_VALIDATION: [&str; 5] = [
    "MethodValidationPostProcessor",
    "MethodValidationInterceptor",
    "ExecutableValidator",
    "forExecutables",
    "validateParameters",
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
        member.kind() == "method_declaration" && !has_modifier(*member, "private") && !has_modifier(*member, "static")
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
                .find_map(|written| constraint(scope, written).map(|(simple, _)| simple.to_string()))
                .filter(|found| cascaded || found != "NotNull");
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
            let condition = parent.child_by_field_name("condition") == Some(current);
            let call = parent.kind() == "method_invocation" && checking(file, parent);
            checked |= condition || call;
            current = parent;
        }
    });
    checked
}

fn checking(file: &SourceFile, call: Node) -> bool {
    let name = call
        .child_by_field_name("name")
        .map_or("", |name| file.text_of(name))
        .to_lowercase();
    let receiver = call
        .child_by_field_name("object")
        .map_or("", |object| file.text_of(object));
    CHECKING.iter().any(|word| name.starts_with(word)) || CHECKERS.iter().any(|checker| receiver.ends_with(checker))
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
        let own_call = file.text.contains(".validate(") || file.text.contains("DubboService");
        if !file.text.contains("org.springframework.stereotype") || own_call {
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
                 bean that is `{}`. Add `@Validated` to `{}`.",
                file.text_of(parameter),
                VALIDATED.rsplit('.').next().unwrap_or(VALIDATED),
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
