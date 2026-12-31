//! How the code reads each name: the members it takes from it, or that it uses the name as a whole, as
//! `referenceMembers` in `preset/syntax/references.mts` says it.
use crate::typescript::ParsedFile;
use crate::typescript::structure::reuse::modules::alias_reads;
use crate::typescript::structure::reuse::references::{Names, by_code_unit};
use crate::typescript::tree::Tree;
use oxc_ast::AstKind;
use oxc_ast::ast::Expression;
use oxc_span::GetSpan;
use std::collections::{BTreeMap, HashSet};

/// The members read from a name, or `None` when some read takes the name itself.
pub type Members = BTreeMap<String, Option<Vec<String>>>;

fn member_of(file: &ParsedFile, tree: &Tree, index: u32) -> Option<String> {
    let parent = tree.kind(tree.parent(index)?);
    let is = |span: oxc_span::Span| tree.is_span(index, span);
    match parent {
        AstKind::StaticMemberExpression(member) if is(member.object.span()) => Some(member.property.name.to_string()),
        AstKind::PrivateFieldExpression(member) if is(member.object.span()) => Some(format!("#{}", member.field.name)),
        AstKind::ComputedMemberExpression(member) if is(member.object.span()) => match &member.expression {
            Expression::StringLiteral(literal) => Some(file.halves.string(literal.value)),
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
                template.quasis.first().map(|quasi| file.halves.template(quasi))
            }
            _ => None,
        },
        AstKind::TSQualifiedName(name) if is(name.left.span()) => Some(name.right.name.to_string()),
        AstKind::JSXMemberExpression(member) if is(member.object.span()) => Some(member.property.name.to_string()),
        _ => None,
    }
}

pub fn of(file: &ParsedFile, tree: &Tree, wanted: &HashSet<&str>) -> Members {
    let names = Names::of(tree);
    let aliases = alias_reads(file);
    let reads: HashSet<u32> = names
        .references
        .iter()
        .filter(|(at, name)| wanted.contains(name) && !aliases.contains(at))
        .map(|(at, _)| *at)
        .collect();
    let mut found: BTreeMap<String, Vec<Option<String>>> = BTreeMap::new();
    for (index, node) in tree.nodes.iter().enumerate() {
        let name = match node.kind {
            AstKind::IdentifierReference(identifier) => identifier.name.as_str(),
            AstKind::JSXIdentifier(identifier) => identifier.name.as_str(),
            AstKind::IdentifierName(identifier) => identifier.name.as_str(),
            _ => continue,
        };
        if wanted.contains(name) && reads.contains(&node.start) {
            let member = member_of(file, tree, index as u32);
            found.entry(name.to_string()).or_default().push(member);
        }
    }
    found
        .into_iter()
        .map(|(name, members)| {
            let all: Option<Vec<String>> = members.into_iter().collect();
            let sorted = all.map(|mut members| {
                members.sort_by(|left, right| by_code_unit(left, right));
                members.dedup();
                members
            });
            (name, sorted)
        })
        .collect()
}
