//! RuleNotRun: a JUnit `TestRule` field that is no `@Rule`, and that nothing else uses.
use super::Context;
use super::fix_helpers::qualify_type;
use super::fixes::Fix;
use super::hierarchy::annotation_names;
use super::junit_init::is_junit4_test_class_of_any_kind;
use super::symbol_key::{SymbolKey, declared_key, reference_key};
use crate::engine::source::{named_children, parent, walk};
use crate::java::helpers::class_members;
use crate::java::helpers::{declarators, has_modifier};
use crate::java::javac::locals::is_use;
use crate::java::types::model::Type;
use tree_sitter::Node;

const STOP_ANNOTATIONS: [&str; 4] = ["ClassRule", "Inject", "Rule", "TightRule"];

fn is_rule(context: &Context, field: Node, declarator: Node) -> bool {
    if has_modifier(field, "private")
        || annotation_names(context, field)
            .iter()
            .any(|name| STOP_ANNOTATIONS.contains(&name.rsplit('.').next().unwrap_or(name)))
    {
        return false;
    }
    matches!(
        context.resolver.declared_type(field, Some(declarator)),
        Some(Type::Class(name, _)) if context.resolver.index.is_subtype(&name, "org.junit.rules.TestRule")
    )
}

fn qualifier_of_member_select(node: Node) -> bool {
    parent(node).is_some_and(|up| {
        matches!(up.kind(), "field_access" | "method_invocation") && up.child_by_field_name("object") == Some(node)
    })
}

pub fn rule_not_run(context: &Context, root: Node) {
    let is_type = |part: &Node| super::shape::is_class(*part) || part.kind() == "annotation_type_declaration";
    let classes = named_children(root).into_iter().filter(is_type);
    let mut rules: Vec<Rule> = classes.flat_map(|class| rules_of(context, class)).collect();
    if rules.is_empty() {
        return;
    }
    walk(root, |node| {
        let written = match node.kind() {
            "identifier" if is_use(node) => Some(node),
            "field_access" => node.child_by_field_name("field"),
            _ => None,
        };
        let is_name = |written: Node| rules.iter().any(|rule| rule.name == context.text(written));
        if !written.is_some_and(is_name) || qualifier_of_member_select(node) {
            return;
        }
        if let Some(found) = reference_key(context, node) {
            rules.retain(|rule| rule.key != found);
        }
    });
    for Rule { declarator, .. } in rules {
        let Some(field) = parent(declarator) else { continue };
        let mut fix = Fix::new();
        let rule = qualify_type(context, field, "org.junit.Rule", &mut fix);
        let fix = fix.insert(field.start_byte(), format!("@{rule} "));
        let name = declarator.child_by_field_name("name");
        let at = name.map_or(declarator.start_byte(), |name| name.start_byte());
        let message = "This TestRule isn't annotated with @Rule, so won't be run.";
        context.report_fixed("RuleNotRun", declarator, at, message, &[fix]);
    }
}

/// A field of a test class that JUnit could run as a rule.
struct Rule<'t> {
    declarator: Node<'t>,
    key: SymbolKey,
    name: &'t str,
}

fn rules_of<'t>(context: &'t Context, class: Node<'t>) -> Vec<Rule<'t>> {
    if context.suppressed("RuleNotRun", class) || !is_junit4_test_class_of_any_kind(context, class) {
        return Vec::new();
    }
    let fields = class_members(class)
        .into_iter()
        .filter(|member| member.kind() == "field_declaration");
    let declared = fields.flat_map(|field| {
        declarators(field)
            .into_iter()
            .map(move |declarator| (field, declarator))
    });
    let rules = declared.filter(|(field, declarator)| {
        !context.suppressed("RuleNotRun", *declarator) && is_rule(context, *field, *declarator)
    });
    let rules = rules.filter_map(|(_, declarator)| {
        Some(Rule {
            declarator,
            key: declared_key(context, declarator)?,
            name: context.text(declarator.child_by_field_name("name")?),
        })
    });
    rules.collect()
}
