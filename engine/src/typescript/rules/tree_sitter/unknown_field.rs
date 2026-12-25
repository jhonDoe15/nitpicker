//! `no-unknown-tree-sitter-field`: `childForFieldName('x')`, `childrenForFieldName('x')` or a comparison of
//! `cursor.currentFieldName` with a field name that the grammar (narrowed to the node types the receiver is tested
//! for) does not define.
use super::grammar::{GrammarFields, grammar_fields_of, normalized, project_grammar_packages};
use super::narrowing::{literal_text, narrowed_types};
use super::{grammar_packages_in_source, grammar_packages_in_wasm, is_tree_sitter_binding, source_of, string_text};
use crate::typescript::rules::Context;
use crate::typescript::rules::signatures::name_of;
use crate::typescript::rules::support::view::Node;
use std::collections::HashSet;

const RULE: &str = "no-unknown-tree-sitter-field";
const FIELD_CALLS: [&str; 2] = ["childForFieldName", "childrenForFieldName"];
const EQUALITY: [&str; 4] = ["===", "==", "!==", "!="];

struct Lookup<'v> {
    node: Node<'v>,
    field: String,
    receiver: Node<'v>,
}

fn message(field: &str, types: &[String]) -> String {
    let place = if types.is_empty() {
        String::new()
    } else {
        format!(" on \"{}\"", types.join("\", \""))
    };
    format!(
        "The grammar does not define a field \"{field}\"{place}, so this lookup always comes back empty and nothing fails. Check the field name against node-types.json of the grammar (the node type may have no fields at all, like a pattern without a name field), or read the child by position or type."
    )
}

fn field_lookup(node: Node) -> Option<Lookup> {
    let callee = node
        .node("callee")
        .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
    if !name_of(callee.node("property")).is_some_and(|name| FIELD_CALLS.contains(&name.as_str())) {
        return None;
    }
    let field = literal_text(node.list("arguments").first().copied().flatten())?;
    Some(Lookup {
        node,
        field,
        receiver: callee.node("object")?,
    })
}

fn cursor_lookup(node: Node) -> Option<Lookup> {
    if !node
        .text("operator")
        .is_some_and(|operator| EQUALITY.contains(&operator.as_ref()))
    {
        return None;
    }
    let (left, right) = (node.node("left")?, node.node("right")?);
    let (member, other) = if left.is("MemberExpression") {
        (left, right)
    } else {
        (right, left)
    };
    let field = literal_text(Some(other))?;
    let cursor = member.is("MemberExpression")
        && !member.flag("computed")
        && name_of(member.node("property")).as_deref() == Some("currentFieldName");
    if cursor {
        Some(Lookup {
            node,
            field,
            receiver: member.node("object")?,
        })
    } else {
        None
    }
}

fn narrowed_fields(grammar: &GrammarFields, types: &[String]) -> Option<HashSet<String>> {
    let sets: Vec<&HashSet<String>> = types.iter().filter_map(|kind| grammar.by_type.get(kind)).collect();
    if sets.is_empty() || sets.len() != types.len() {
        return None;
    }
    Some(sets.into_iter().flatten().cloned().collect())
}

fn is_unknown(field: &str, grammars: &[GrammarFields], types: &[String]) -> bool {
    let typed: Vec<HashSet<String>> = grammars
        .iter()
        .filter_map(|grammar| narrowed_fields(grammar, types))
        .collect();
    if !typed.is_empty() {
        return typed.iter().all(|fields| !fields.contains(field));
    }
    grammars.iter().all(|grammar| !grammar.all.contains(field))
}

/// `path.dirname(path.resolve(filename))`.
pub(crate) fn directory_of(path: &str) -> String {
    let absolute = if path.starts_with('/') {
        path.to_string()
    } else {
        format!(
            "{}/{path}",
            std::env::current_dir()
                .map(|dir| dir.display().to_string())
                .unwrap_or_default()
        )
    };
    let resolved = normalized(&absolute);
    match resolved.rfind('/') {
        Some(0) | None => "/".to_string(),
        Some(slash) => resolved[..slash].to_string(),
    }
}

pub fn check(context: &mut Context) {
    let Some((view, scopes)) = context.estree else { return };
    let (mut sources, mut literals, mut lookups, mut uses) = (Vec::new(), Vec::new(), Vec::new(), false);
    for node in view.nodes() {
        if node.is("ImportDeclaration") || node.is("ImportExpression") || node.is("CallExpression") {
            if let Some(source) = source_of(node) {
                uses |= is_tree_sitter_binding(&source);
                sources.push(source);
            }
        }
        if (node.is("Literal") || node.is("TemplateElement"))
            && let Some(text) = string_text(node)
        {
            literals.push(text);
        }
        let lookup = if node.is("CallExpression") {
            field_lookup(node)
        } else if node.is("BinaryExpression") {
            cursor_lookup(node)
        } else {
            None
        };
        lookups.extend(lookup);
    }
    if !uses || lookups.is_empty() {
        return;
    }
    let directory = directory_of(context.file.path);
    let own: Vec<String> = sources
        .iter()
        .flat_map(|text| grammar_packages_in_source(text))
        .chain(literals.iter().flat_map(|text| grammar_packages_in_wasm(text)))
        .collect();
    let packages = if own.is_empty() {
        project_grammar_packages(&directory)
    } else {
        own
    };
    let grammars: Vec<GrammarFields> = packages
        .iter()
        .filter_map(|name| grammar_fields_of(&directory, name))
        .collect();
    if grammars.is_empty() {
        return;
    }
    let mut found = Vec::new();
    for lookup in lookups {
        let types = narrowed_types(scopes, context.file.text, lookup.node, lookup.receiver);
        if is_unknown(&lookup.field, &grammars, &types) {
            found.push((lookup.node.start(), lookup.node.end(), message(&lookup.field, &types)));
        }
    }
    for (start, end, message) in found {
        context.report_range(RULE, start, Some(end), message);
    }
}
