//! UnsafeWildcard (Error Prone 2.50.0): a `? super L` type argument that can break the bound of the parameter it fills,
//! where a `null` can stand for a value of that type. The check walks (`unsafe_wildcard_rule`) the type of each
//! `extends`/`implements` clause, uninitialized non-final field, explicit method type argument and `new`, the inferred
//! type arguments of a generic call, and the type each `null` is checked against (`unsafe_wildcard_targets`).
//!
//! Nothing is reported when no `? super` argument of the run can break its bound (the run-level gate in
//! `types::super_wildcards`). Otherwise the written sites are reported here. A site whose type comes from inference or
//! from a declaration elsewhere is reported by Error Prone only if a type with such an argument can reach it; where
//! the file's taint (`unsafe_wildcard_taint`) says it can, the file goes back to Error Prone.
use super::Context;
use super::unsafe_wildcard_rule::{Verdict, check, has_lower_bound};
use super::unsafe_wildcard_taint::Taint;
use super::unsafe_wildcard_targets::{Target, Targets, null_typed, outermost};
use super::unsafe_wildcard_world::{At, Classes};
use crate::engine::nodes::java_kinds::Tag;
use crate::engine::source::Up;
use crate::engine::source::{children, named_children, walk};
use crate::java::types::model::{Type, target};
use crate::java::types::super_wildcards::{WrittenSafety, harmless_escapes};
use crate::java::types::wildcard_names::{decoded, has_word, spells_wildcard};
use std::collections::HashSet;
use tree_sitter::Node;

const CHECK: &str = "UnsafeWildcard";

struct Site<'t> {
    header: &'static str,
    kind: Type,
    /// The written nodes the type is printed from: an annotation there would be printed too.
    written: Vec<Node<'t>>,
    at: Node<'t>,
    offset: Option<usize>,
}

/// Where javac puts a written type tree: the `<` of a parameterized type.
fn type_position(written: Node) -> Option<usize> {
    let list = children(written)
        .into_iter()
        .find(|part| part.kind() == "type_arguments")
        .filter(|_| written.kind() == "generic_type")?;
    Some(list.start_byte())
}

/// Whether an annotation in the written nodes may be a type annotation, which javac prints inside the type.
fn type_annotated(context: &Context, nodes: &[Node]) -> bool {
    let index = context.resolver.index;
    let mut found = false;
    for node in nodes {
        walk(*node, |part| {
            if !matches!(part.kind(), "marker_annotation" | "annotation") {
                return;
            }
            let name = part
                .child_by_field_name("name")
                .map(|name| context.file.text_of(name))
                .unwrap_or_default();
            let class = context.resolver.class_name(part, name);
            let declaration_only = class
                .as_deref()
                .and_then(|class| index.get(class))
                .is_some_and(|info| info.targets.is_none_or(|bits| bits & target::bit("TYPE_USE") == 0));
            found |= !declaration_only;
        });
    }
    found
}

/// The sites whose type the file writes: supertypes, uninitialized fields, explicit type arguments and `new`.
fn written_sites<'t>(
    context: &'t Context<'t>,
    root: Node<'t>,
    taint: &Taint,
    sites: &mut Vec<Site<'t>>,
    unsure: &mut bool,
) {
    let printing = context.resolver.printing();
    let typed = |written: Node| printing.generic_type_node(written);
    walk(root, |node| {
        let file = context.file;
        let mut add =
            |header: &'static str, written: Node<'t>, at: Node<'t>, offset: Option<usize>, extra: Vec<Node<'t>>| {
                if !file.text_of(written).contains("super") {
                    return;
                }
                match typed(written) {
                    Some(kind) => sites.push(Site {
                        header,
                        kind,
                        written: [vec![written], extra].concat(),
                        at,
                        offset,
                    }),
                    None => *unsure = true,
                }
            };
        match node.tag() {
            "superclass" | "super_interfaces" | "extends_interfaces" => {
                let list = named_children(node);
                let types = list.iter().flat_map(|part| {
                    if part.kind() == "type_list" {
                        named_children(*part)
                    } else {
                        vec![*part]
                    }
                });
                for written in types {
                    add(
                        "Unsafe wildcard type: ",
                        written,
                        written,
                        type_position(written),
                        Vec::new(),
                    );
                }
            }
            "field_declaration" if !crate::java::helpers::has_modifier(node, "final") => {
                let Some(written) = node.child_by_field_name("type") else {
                    return;
                };
                for declarator in children(node)
                    .into_iter()
                    .filter(|part| part.kind() == "variable_declarator" && part.child_by_field_name("value").is_none())
                {
                    let offset = declarator.child_by_field_name("name").map(|name| name.start_byte());
                    if !file.text_of(written).contains("super") {
                        continue;
                    }
                    match printing.generic_declared_type(node, Some(declarator)) {
                        Some(kind) => sites.push(Site {
                            header: "Uninitialized field with unsafe wildcard type: ",
                            kind,
                            written: super::unsafe_wildcard_targets::heads(node),
                            at: declarator,
                            offset,
                        }),
                        None => *unsure = true,
                    }
                }
            }
            "method_invocation" | "explicit_constructor_invocation" => {
                let arguments = node
                    .child_by_field_name("type_arguments")
                    .map(named_children)
                    .unwrap_or_default();
                for written in arguments.into_iter().filter(|part| !part.kind().ends_with("comment")) {
                    add(
                        "Unsafe wildcard type: ",
                        written,
                        written,
                        type_position(written),
                        Vec::new(),
                    );
                }
                if node.child_by_field_name("type_arguments").is_none() && taint.tainted(node) {
                    let generic = context
                        .resolver
                        .resolve_call(node)
                        .is_none_or(|call| !call.method.type_parameters.is_empty());
                    *unsure |= node.kind() == "explicit_constructor_invocation" || generic;
                }
            }
            "object_creation_expression" => {
                let Some(written) = node.child_by_field_name("type") else {
                    return;
                };
                let body = children(node).iter().any(|part| part.kind() == "class_body");
                let diamond = written.kind() == "generic_type"
                    && children(written)
                        .iter()
                        .any(|part| part.kind() == "type_arguments" && named_children(*part).is_empty());
                let outer = children(node).first().is_some_and(|first| first.kind() != "new");
                if diamond || outer {
                    *unsure |= taint.tainted(node) || (outer && file.text_of(written).contains("super"));
                } else if body {
                    add(
                        "Unsafe wildcard type: ",
                        written,
                        written,
                        type_position(written),
                        Vec::new(),
                    );
                } else {
                    add(
                        "Unsafe wildcard type argument: ",
                        written,
                        node,
                        Some(node.start_byte()),
                        Vec::new(),
                    );
                }
            }
            _ => {}
        }
    });
}

/// The `null` sites, each the outermost expression of the null type, checked against the type its place asks for.
fn null_sites<'t>(targets: &Targets<'t>, root: Node<'t>, taint: &Taint, sites: &mut Vec<Site<'t>>, unsure: &mut bool) {
    let mut seen = HashSet::new();
    walk(root, |node| {
        if node.tag() == "switch_expression" && null_switch(node) {
            *unsure = true;
        }
        if node.tag() != "null_literal" {
            return;
        }
        let expression = outermost(node);
        if !seen.insert(expression.id()) {
            return;
        }
        let offset = if expression.kind() == "ternary_expression" {
            children(expression)
                .into_iter()
                .find(|part| part.kind() == "?")
                .map(|part| part.start_byte())
        } else {
            Some(expression.start_byte())
        };
        let header = "Cast to wildcard type unsafe: ";
        match targets.place(expression) {
            Target::Known(kind, written) => sites.push(Site {
                header,
                kind,
                written,
                at: expression,
                offset,
            }),
            Target::Bounds(kinds, written) => {
                for kind in kinds {
                    sites.push(Site {
                        header: "Cast to wildcard type unsafe: bound ",
                        kind,
                        written: written.clone(),
                        at: expression,
                        offset,
                    });
                }
            }
            Target::Unknown => *unsure |= taint.tainted(expression),
            Target::Unchecked => {}
        }
    });
}

/// A switch expression whose every result is `null`: what javac types it as is not modelled.
fn null_switch(switch: Node) -> bool {
    let mut results = Vec::new();
    walk(switch, |part| {
        if matches!(part.kind(), "yield_statement")
            || (part.kind() == "expression_statement" && part.up().is_some_and(|rule| rule.kind() == "switch_rule"))
        {
            results.extend(part.named_child(0));
        }
    });
    !results.is_empty() && results.into_iter().all(null_typed)
}

pub fn unsafe_wildcard(context: &Context, root: Node) {
    let index = context.resolver.index;
    if !index.super_wildcards_may_report() {
        return;
    }
    let file = context.file;
    let Some((sources, class_names)) = index.unsafe_wildcard_names() else {
        context.hand_back(CHECK, root);
        return;
    };
    if file.text.contains("\\u") && !harmless_escapes(file) {
        let text = decoded(&file.text);
        let names = class_names.in_text(&text);
        if spells_wildcard(&text) || sources.names.union(&names).any(|name| has_word(&text, name)) {
            context.hand_back(CHECK, root);
        }
        return;
    }
    let lombok = index.lombok && file.text.contains("lombok") && file.text.contains("super");
    if lombok || root.has_error() {
        context.hand_back(CHECK, root);
        return;
    }
    let run: HashSet<String> = sources.names.union(&class_names.in_text(&file.text)).cloned().collect();
    let classes = Classes {
        context,
        safety: WrittenSafety::new(index),
    };
    let taint = Taint::new(context, &classes.safety, &run, &sources.classes);
    let mut sites = Vec::new();
    let mut unsure = false;
    written_sites(context, root, &taint, &mut sites, &mut unsure);
    let targets = Targets {
        context,
        printing: context.resolver.printing(),
        classes: &classes,
    };
    null_sites(&targets, root, &taint, &mut sites, &mut unsure);
    if unsure {
        context.hand_back(CHECK, root);
        return;
    }
    let mut rows = Vec::new();
    for site in sites.iter().filter(|site| has_lower_bound(&site.kind)) {
        match check(
            &At {
                classes: &classes,
                at: site.at,
            },
            site.header,
            &site.kind,
        ) {
            Verdict::NoRow => {}
            Verdict::Row(message) => match site.offset {
                Some(offset) if !type_annotated(context, &site.written) => rows.push((site.at, offset, message)),
                _ => {
                    context.hand_back(CHECK, root);
                    return;
                }
            },
            Verdict::Unsure => {
                context.hand_back(CHECK, root);
                return;
            }
        }
    }
    for (at, offset, message) in rows {
        context.report(CHECK, at, offset, &message);
    }
}
