//! Unions of object types that one literal property tells apart.
use super::super::model::ClosedSet;
use oxc_ast::AstKind;
use oxc_ast::ast::{PropertyKey, TSLiteral, TSSignature, TSType, TSTypeName};
use oxc_semantic::Semantic;
use std::collections::HashMap;

type Tags = HashMap<String, String>;

fn tags(members: &[TSSignature]) -> Tags {
    let tagged = members.iter().filter_map(|member| {
        let TSSignature::TSPropertySignature(property) = member else {
            return None;
        };
        let PropertyKey::StaticIdentifier(key) = &property.key else {
            return None;
        };
        let TSType::TSLiteralType(literal) = &property.type_annotation.as_ref()?.type_annotation else {
            return None;
        };
        let TSLiteral::StringLiteral(text) = &literal.literal else {
            return None;
        };
        Some((key.name.to_string(), text.value.as_str()?.to_string()))
    });
    tagged.collect()
}

/// The literal properties of every object type that the file declares by name.
fn declared(semantic: &Semantic) -> HashMap<String, Tags> {
    let found = semantic.nodes().iter().filter_map(|node| match node.kind() {
        AstKind::TSInterfaceDeclaration(interface) => Some((interface.id.name.to_string(), tags(&interface.body.body))),
        AstKind::TSTypeAliasDeclaration(alias) => match &alias.type_annotation {
            TSType::TSTypeLiteral(literal) => Some((alias.id.name.to_string(), tags(&literal.members))),
            _ => None,
        },
        _ => None,
    });
    found.collect()
}

fn shape(kind: &TSType, known: &HashMap<String, Tags>) -> Option<Tags> {
    match kind {
        TSType::TSTypeLiteral(literal) => Some(tags(&literal.members)),
        TSType::TSTypeReference(named) => match &named.type_name {
            TSTypeName::IdentifierReference(name) => known.get(name.name.as_str()).cloned(),
            _ => None,
        },
        _ => None,
    }
}

pub fn sets(semantic: &Semantic, file: &str) -> Vec<ClosedSet> {
    let known = declared(semantic);
    let mut found = Vec::new();
    for node in semantic.nodes().iter() {
        let AstKind::TSTypeAliasDeclaration(alias) = node.kind() else {
            continue;
        };
        let TSType::TSUnionType(union) = &alias.type_annotation else {
            continue;
        };
        let Some(shapes) = union
            .types
            .iter()
            .map(|kind| shape(kind, &known))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let Some(first) = shapes.first() else { continue };
        for tag in first.keys() {
            let Some(members) = shapes
                .iter()
                .map(|shape| shape.get(tag).cloned())
                .collect::<Option<Vec<_>>>()
            else {
                continue;
            };
            let name = alias.id.name.to_string();
            let (file, tag) = (file.to_string(), Some(tag.clone()));
            found.push(ClosedSet {
                name,
                members,
                file,
                qualified: false,
                tag,
            });
        }
    }
    found
}
