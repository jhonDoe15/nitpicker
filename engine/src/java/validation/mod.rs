//! `ConfigurationPropertiesNotValidated` (#5012): Spring Boot checks the constraints of a `@ConfigurationProperties`
//! class only when the class is `@Validated`, so without it the application starts with any value.
mod methods;
mod nested;
mod provider;
mod shape;

use crate::engine::finding::Finding;
use crate::engine::source::{SourceFile, named_children, parent, walk};
use crate::engine::{FileRule, Project};
use crate::java::helpers::{annotation_names, has_modifier, report};
use crate::java::types::index::TypeIndex;
use crate::java::types::project::JavaProject;
use crate::java::types::scope::{FileScope, class_at};
use crate::java::wiring::in_main;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use tree_sitter::Node;

pub use methods::ServiceConstraintsNotValidated;
pub use nested::NestedConstraintsNotCascaded;
pub use provider::ValidationProviderMissing;

pub const ID: &str = "ConfigurationPropertiesNotValidated";

const PROPERTIES: &str = "org.springframework.boot.context.properties.ConfigurationProperties";
/// Boot 1 checks every properties class when a provider is there; only from Boot 2 on, which has this binder, does it
/// need `@Validated`. The `jakarta` packages arrive with Boot 3.
const BINDER: &str = "org.springframework.boot.context.properties.bind.Binder";
const VALIDATED: &str = "org.springframework.validation.annotation.Validated";
/// A bean of this name is applied to every properties class, and may well check the constraints itself.
const OWN_VALIDATOR: [&str; 2] = ["configurationPropertiesValidator", "VALIDATOR_BEAN_NAME"];
/// Constraint names no other common annotation has, read as constraints under an on-demand import.
const SHARED_NAMES: [&str; 14] = [
    "NotNull",
    "NotBlank",
    "NotEmpty",
    "Min",
    "Max",
    "Size",
    "Positive",
    "PositiveOrZero",
    "Negative",
    "Pattern",
    "Email",
    "DecimalMin",
    "DecimalMax",
    "Digits",
];
const CONSTRAINTS: [&str; 3] = [
    "jakarta.validation.constraints.",
    "javax.validation.constraints.",
    "org.hibernate.validator.constraints.",
];

#[derive(Default)]
pub struct ConfigurationPropertiesNotValidated {
    /// Each finding with the simple name of its class.
    pending: Mutex<Vec<(String, Finding)>>,
    /// Return types of `@Validated` methods: a `@Bean` method turns validation on for what it builds.
    validated_beans: Mutex<Vec<String>>,
    own_validator: AtomicBool,
}

/// Whether the written name of an annotation means the full one: written out, imported by name, or covered by an
/// on-demand import. Nothing here needs the annotation's jar.
fn names(scope: &FileScope, written: &str, full: &str) -> bool {
    let Some((package, simple)) = full.rsplit_once('.') else {
        return false;
    };
    written == full
        || written == simple
            && match scope.single.get(simple) {
                Some(imported) => imported == full,
                None => scope.on_demand.iter().any(|open| open == package),
            }
}

/// The simple name of a constraint annotation, and whether it is a `jakarta` one.
fn constraint<'f>(scope: &FileScope, written: &'f str) -> Option<(&'f str, bool)> {
    let simple = written.rsplit('.').next().unwrap_or(written);
    let full = if written.contains('.') {
        written
    } else {
        scope.single.get(written).map_or(written, String::as_str)
    };
    let imported = CONSTRAINTS.iter().any(|from| full.starts_with(from));
    let on_demand = SHARED_NAMES.contains(&written)
        && !scope.single.contains_key(written)
        && scope
            .on_demand
            .iter()
            .any(|open| CONSTRAINTS.iter().any(|from| from.strip_suffix('.') == Some(open)));
    let jakarta =
        full.starts_with("jakarta.") || on_demand && scope.on_demand.iter().any(|open| open.starts_with("jakarta."));
    (imported || on_demand).then_some((simple, jakarta))
}

/// Whether an annotation is `@Validated` or carries it, however deep.
fn turns_on(index: &TypeIndex, annotation: &str, depth: usize) -> bool {
    annotation == VALIDATED
        || depth < 5
            && index.get(annotation).is_some_and(|found| {
                found
                    .class_annotations
                    .iter()
                    .any(|meta| turns_on(index, meta, depth + 1))
            })
}

/// Whether the class or anything it extends or implements turns validation on.
fn validated(index: &TypeIndex, scope: &FileScope, written: &[&str], class: Option<String>) -> bool {
    let on_itself = |name: &&str| {
        names(scope, name, VALIDATED) || turns_on(index, scope.single.get(*name).map_or(name, String::as_str), 0)
    };
    if written.iter().any(on_itself) {
        return true;
    }
    let mut open: Vec<String> = class.into_iter().collect();
    let mut seen = 0;
    while let Some(info) = open.pop().and_then(|name| index.get(&name)) {
        if info.class_annotations.iter().any(|name| turns_on(index, name, 0)) {
            return true;
        }
        seen += 1;
        if seen < 32 {
            open.extend(info.superclass.iter().chain(&info.interfaces).cloned());
        }
    }
    false
}

fn simple(written: &str) -> &str {
    let bare = written.split('<').next().unwrap_or(written);
    bare.rsplit('.').next().unwrap_or(bare).trim()
}

fn is_getter(file: &SourceFile, method: Node) -> bool {
    let name = method.child_by_field_name("name").map_or("", |name| file.text_of(name));
    let takes_nothing = method
        .child_by_field_name("parameters")
        .is_some_and(|list| named_children(list).is_empty());
    takes_nothing && (name.starts_with("get") || name.starts_with("is"))
}

/// The first field, record component or getter that carries a constraint, and the constraint.
fn constrained<'f>(file: &'f SourceFile, scope: &FileScope, class: Node) -> Option<(&'f str, (&'f str, bool))> {
    let components = class
        .child_by_field_name("parameters")
        .map(named_children)
        .unwrap_or_default();
    let members = class
        .child_by_field_name("body")
        .map(named_children)
        .unwrap_or_default();
    components.into_iter().chain(members).find_map(|member| {
        if !matches!(
            member.kind(),
            "formal_parameter" | "field_declaration" | "method_declaration"
        ) || has_modifier(member, "static")
            || member.kind() == "method_declaration" && !is_getter(file, member)
        {
            return None;
        }
        let found = annotation_names(file, member)
            .into_iter()
            .find_map(|written| constraint(scope, written))?;
        let named = member
            .child_by_field_name("declarator")
            .unwrap_or(member)
            .child_by_field_name("name")?;
        Some((file.text_of(named), found))
    })
}

/// A member class of a properties class is bound through it, so the outer one's annotations decide.
fn bound_through_outer(file: &SourceFile, scope: &FileScope, class: Node) -> bool {
    std::iter::successors(parent(class), |node| parent(*node)).any(|outer| {
        annotation_names(file, outer)
            .iter()
            .any(|name| names(scope, name, PROPERTIES))
    })
}

impl FileRule for ConfigurationPropertiesNotValidated {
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
        if OWN_VALIDATOR.iter().any(|name| file.text.contains(name)) {
            self.own_validator.store(true, Ordering::Relaxed);
        }
        if file.text.contains("Validated") {
            self.remember_validated_methods(file);
        }
        if file.text.contains("ConfigurationProperties") && !file.text.contains(".validate(") {
            self.candidates(file, project);
        }
    }
    fn finish(&self, _project: &Project, out: &mut Vec<Finding>) {
        let silenced = self.own_validator.swap(false, Ordering::Relaxed);
        let Ok(mut pending) = self.pending.lock() else { return };
        if silenced {
            pending.clear();
        }
        let beans = self
            .validated_beans
            .lock()
            .map(|mut beans| std::mem::take(&mut *beans))
            .unwrap_or_default();
        out.extend(
            pending
                .drain(..)
                .filter(|(class, _)| !beans.contains(class))
                .map(|(_, finding)| finding),
        );
    }
}

impl ConfigurationPropertiesNotValidated {
    fn remember_validated_methods(&self, file: &SourceFile) {
        walk(file.tree.root_node(), |node| {
            if node.kind() != "method_declaration"
                || !annotation_names(file, node)
                    .iter()
                    .any(|name| simple(name) == "Validated")
            {
                return;
            }
            if let (Some(returns), Ok(mut beans)) = (node.child_by_field_name("type"), self.validated_beans.lock()) {
                beans.push(simple(file.text_of(returns)).to_string());
            }
        });
    }

    fn candidates(&self, file: &SourceFile, project: &JavaProject) {
        let scope = FileScope::of(file);
        let mut found = Vec::new();
        walk(file.tree.root_node(), |node| {
            if !matches!(node.kind(), "class_declaration" | "record_declaration") || has_modifier(node, "abstract") {
                return;
            }
            let annotations = annotation_names(file, node);
            let bound = annotations.iter().any(|name| names(&scope, name, PROPERTIES))
                && !bound_through_outer(file, &scope, node);
            if !bound || validated(&project.index, &scope, &annotations, class_at(&scope, node, node)) {
                return;
            }
            let (Some(name), Some((member, (constraint, jakarta)))) =
                (node.child_by_field_name("name"), constrained(file, &scope, node))
            else {
                return;
            };
            if !jakarta && !project.index.has(BINDER) {
                return;
            }
            let message = format!(
                "`@{constraint}` on `{member}` is never checked: Spring Boot validates a `@ConfigurationProperties` \
                 class only when it is `@Validated`. Add `@Validated` to `{}`.",
                file.text_of(name)
            );
            let mut one = Vec::new();
            report(&mut one, file, name, ID, message);
            found.extend(one.into_iter().map(|finding| (file.text_of(name).to_string(), finding)));
        });
        if let Ok(mut pending) = self.pending.lock() {
            pending.append(&mut found);
        }
    }
}
