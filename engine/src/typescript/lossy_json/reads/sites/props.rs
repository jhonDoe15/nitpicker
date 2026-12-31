//! `JSON.parse(JSON.stringify(x))` handed to a page or a component as a prop.
use crate::typescript::lossy_json::project::{File, Top, declared};
use crate::typescript::lossy_json::reads::raw::is_json_call;
use crate::typescript::lossy_json::reads::{Read, Start};
use crate::typescript::lossy_json::types::{Lost, lost};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    CallExpression, ExportDefaultDeclarationKind, Expression, FormalParameters, JSXAttributeName, JSXElementName,
    PropertyKey, Statement, TSSignature, TSType,
};
use oxc_semantic::NodeId;
use oxc_span::GetSpan;

pub const LOADERS: [&str; 2] = ["getServerSideProps", "getStaticProps"];

/// What the parameter of a component says about one prop.
fn prop(file: &File, params: &FormalParameters, name: &str) -> Option<(String, Vec<Lost>)> {
    let written = &params.items.first()?.type_annotation.as_ref()?.type_annotation;
    let lost: Vec<Lost> = lost(file.module, written)
        .into_iter()
        .filter(|lost| lost.path.first().is_some_and(|first| first == name))
        .map(|lost| Lost {
            path: lost.path[1..].to_vec(),
            kind: lost.kind,
        })
        .collect();
    let own = match written {
        TSType::TSTypeLiteral(literal) => literal.members.iter().find_map(|member| match member {
            TSSignature::TSPropertySignature(property) if property.key.is_specific_static_name(name) => property
                .type_annotation
                .as_ref()
                .map(|annotation| annotation.type_annotation.span()),
            _ => None,
        }),
        _ => None,
    };
    let shown = file.nodes.text(own.unwrap_or_else(|| written.span()));
    Some((shown.to_string(), lost))
}

fn prop_of(file: &File, found: Top, name: &str) -> Option<(String, Vec<Lost>)> {
    let params = match found {
        Top::Function(function) => &function.params,
        other => match other.value()?.get_inner_expression() {
            Expression::ArrowFunctionExpression(arrow) => &arrow.params,
            _ => return None,
        },
    };
    prop(file, params, name)
}

/// The component that the file exports by default.
pub fn page<'b>(file: &File<'b>) -> Option<&'b str> {
    file.module.program.body.iter().find_map(|statement| match statement {
        Statement::ExportDefaultDeclaration(export) => match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(found) => found.id.as_ref().map(|id| id.name.as_str()),
            ExportDefaultDeclarationKind::Identifier(name) => Some(name.name.as_str()),
            _ => None,
        },
        _ => None,
    })
}

/// The component and prop that the value at `id` is handed to.
fn target<'b>(file: &File<'b>, id: NodeId) -> Option<(&'b str, &'b str)> {
    let (holder, kind) = file.nodes.above(id);
    match kind {
        AstKind::JSXExpressionContainer(_) => {
            let nodes = file.nodes.semantic.nodes();
            let AstKind::JSXAttribute(attribute) = nodes.parent_node(holder).kind() else {
                return None;
            };
            let JSXAttributeName::Identifier(name) = &attribute.name else {
                return None;
            };
            let element = nodes.ancestor_kinds(holder).find_map(|kind| match kind {
                AstKind::JSXOpeningElement(element) => Some(element),
                _ => None,
            })?;
            let JSXElementName::IdentifierReference(component) = &element.name else {
                return None;
            };
            Some((component.name.as_str(), name.name.as_str()))
        }
        AstKind::ObjectProperty(property) => {
            let PropertyKey::StaticIdentifier(key) = &property.key else {
                return None;
            };
            let nodes = file.nodes.semantic.nodes();
            let props = nodes.ancestor_kinds(holder).any(|kind| {
                matches!(kind, AstKind::ObjectProperty(outer)
                    if matches!(&outer.key, PropertyKey::StaticIdentifier(name) if name.name == "props"))
            });
            let loads = nodes.ancestor_kinds(holder).any(|kind| match kind {
                AstKind::VariableDeclarator(declarator) => declarator
                    .id
                    .get_binding_identifier()
                    .is_some_and(|name| LOADERS.contains(&name.name.as_str())),
                AstKind::Function(function) => function
                    .id
                    .as_ref()
                    .is_some_and(|name| LOADERS.contains(&name.name.as_str())),
                _ => false,
            });
            (props && loads).then(|| page(file).map(|page| (page, key.name.as_str())))?
        }
        _ => None,
    }
}

pub(super) fn read<'b>(file: &File<'b>, id: NodeId, call: &'b CallExpression<'b>) -> Option<Read<'b>> {
    if !is_json_call(file, call, "parse") {
        return None;
    }
    let Some(Expression::CallExpression(written)) = call.arguments.first()?.as_expression() else {
        return None;
    };
    if !is_json_call(file, written, "stringify") {
        return None;
    }
    let (component, name) = target(file, id)?;
    let (shown, lost) = declared(file, component, &mut |file, found| prop_of(file, found, name)).flatten()?;
    Some(Read {
        at: call.span,
        node: id,
        written: shown,
        lost,
        around: 0,
        held: None,
        raw: Default::default(),
        start: Start::Prop(component, name),
        flattened: true,
    })
}
