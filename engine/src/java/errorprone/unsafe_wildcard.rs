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
                .map_or_default(|name| context.file.text_of(name));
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

/// The sites found so far, and whether one of them has a type the engine doesn't know.
#[derive(Default)]
struct Sites<'t> {
    found: Vec<Site<'t>>,
    is_unsure: bool,
}

impl<'t> Sites<'t> {
    fn add(&mut self, kind: Option<Type>, site: impl FnOnce(Type) -> Site<'t>) {
        match kind {
            Some(kind) => self.found.push(site(kind)),
            None => self.is_unsure = true,
        }
    }

    /// A type written in a place javac checks as it stands.
    fn add_written(&mut self, context: &'t Context<'t>, written: Node<'t>) {
        if context.text(written).contains("super") {
            let kind = context.resolver.printing().generic_type_node(written);
            self.add(kind, |kind| Site {
                header: "Unsafe wildcard type: ",
                kind,
                written: vec![written],
                at: written,
                offset: type_position(written),
            });
        }
    }

    fn add_fields(&mut self, context: &'t Context<'t>, field: Node<'t>) {
        let written = field.child_by_field_name("type");
        if !written.is_some_and(|written| context.text(written).contains("super")) {
            return;
        }
        let declarators = children(field)
            .into_iter()
            .filter(|part| part.kind() == "variable_declarator" && part.child_by_field_name("value").is_none());
        for declarator in declarators {
            let kind = context
                .resolver
                .printing()
                .generic_declared_type(field, Some(declarator));
            self.add(kind, |kind| Site {
                header: "Uninitialized field with unsafe wildcard type: ",
                kind,
                written: super::unsafe_wildcard_targets::heads(field),
                at: declarator,
                offset: declarator.child_by_field_name("name").map(|name| name.start_byte()),
            });
        }
    }

    fn add_creation(&mut self, (context, taint): (&'t Context<'t>, &Taint), creation: Node<'t>) {
        let Some(written) = creation.child_by_field_name("type") else {
            return;
        };
        let parts = children(creation);
        let is_empty = |part: &Node| part.kind() == "type_arguments" && named_children(*part).is_empty();
        let is_diamond = written.kind() == "generic_type" && children(written).iter().any(is_empty);
        let is_inner = parts.first().is_some_and(|first| first.kind() != "new");
        let has_super = context.text(written).contains("super");
        if is_diamond || is_inner {
            self.is_unsure |= taint.tainted(creation) || is_inner && has_super;
        } else if parts.iter().any(|part| part.kind() == "class_body") {
            self.add_written(context, written);
        } else if has_super {
            let kind = context.resolver.printing().generic_type_node(written);
            self.add(kind, |kind| Site {
                header: "Unsafe wildcard type argument: ",
                kind,
                written: vec![written],
                at: creation,
                offset: Some(creation.start_byte()),
            });
        }
    }
}

/// Finds the sites whose type the file writes: supertypes, uninitialized fields, explicit type arguments and `new`.
fn written_sites<'t>(context: &'t Context<'t>, root: Node<'t>, taint: &Taint, sites: &mut Sites<'t>) {
    walk(root, |node| match node.tag() {
        "superclass" | "super_interfaces" | "extends_interfaces" => {
            let types = named_children(node).into_iter().flat_map(|part| match part.kind() {
                "type_list" => named_children(part),
                _ => vec![part],
            });
            types.for_each(|written| sites.add_written(context, written));
        }
        "field_declaration" if !crate::java::helpers::has_modifier(node, "final") => sites.add_fields(context, node),
        "method_invocation" | "explicit_constructor_invocation" => {
            let arguments = node.child_by_field_name("type_arguments");
            let written = arguments.map_or_default(named_children).into_iter();
            for written in written.filter(|part| !part.kind().ends_with("comment")) {
                sites.add_written(context, written);
            }
            if arguments.is_none() && taint.tainted(node) {
                let call = context.resolver.resolve_call(node);
                let is_generic = call.is_none_or(|call| !call.method.type_parameters.is_empty());
                sites.is_unsure |= node.kind() == "explicit_constructor_invocation" || is_generic;
            }
        }
        "object_creation_expression" => sites.add_creation((context, taint), node),
        _ => {}
    });
}

/// The `null` sites, each the outermost expression of the null type, checked against the type its place asks for.
fn null_sites<'t>(targets: &Targets<'t>, root: Node<'t>, taint: &Taint, sites: &mut Sites<'t>) {
    let mut seen = HashSet::new();
    walk(root, |node| {
        if node.tag() == "switch_expression" && null_switch(node) {
            sites.is_unsure = true;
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
            Target::Known(kind, written) => sites.found.push(Site {
                header,
                kind,
                written,
                at: expression,
                offset,
            }),
            Target::Bounds(kinds, written) => {
                for kind in kinds {
                    sites.found.push(Site {
                        header: "Cast to wildcard type unsafe: bound ",
                        kind,
                        written: written.clone(),
                        at: expression,
                        offset,
                    });
                }
            }
            Target::Unknown => sites.is_unsure |= taint.tainted(expression),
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
    let mut sites = Sites::default();
    written_sites(context, root, &taint, &mut sites);
    let targets = Targets {
        context,
        printing: context.resolver.printing(),
        classes: &classes,
    };
    null_sites(&targets, root, &taint, &mut sites);
    let rows = if sites.is_unsure {
        None
    } else {
        rows(&classes, &sites.found)
    };
    let Some(rows) = rows else {
        context.hand_back(CHECK, root);
        return;
    };
    for (at, offset, message) in rows {
        context.report(CHECK, at, offset, &message);
    }
}

/// What is reported where; none when the engine can't tell for one of the sites.
fn rows<'t>(classes: &Classes, sites: &[Site<'t>]) -> Option<Vec<(Node<'t>, usize, String)>> {
    let mut rows = Vec::new();
    for site in sites.iter().filter(|site| has_lower_bound(&site.kind)) {
        match check(&At { classes, at: site.at }, site.header, &site.kind) {
            Verdict::NoRow => {}
            Verdict::Row(message) if !type_annotated(classes.context, &site.written) => {
                rows.push((site.at, site.offset?, message));
            }
            Verdict::Row(_) | Verdict::Unsure => return None,
        }
    }
    Some(rows)
}
