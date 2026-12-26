use super::Found;
use super::result::{self, Returns};
use super::tested::tested;
use crate::context::calls::{Function, Parameter, ReturnType};
use crate::typescript::calls::sites::Site;
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, TSType, TSTypeAnnotation};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::GetSpan;

fn return_type(site: &Site, annotation: Option<&TSTypeAnnotation>) -> Option<ReturnType> {
    let written = &annotation?.type_annotation;
    let span = written.span();
    let (mut named, mut shared) = (false, false);
    if let TSType::TSTypeReference(reference) = written {
        named = true;
        let name = site
            .file
            .slice(reference.type_name.span().start, reference.type_name.span().end);
        let scoping = site.semantic.scoping();
        shared = scoping.get_root_binding(name.into()).is_none_or(|symbol| {
            let declared = scoping.symbol_declaration(symbol);
            let parent = site.kind(site.semantic.nodes().parent_id(declared));
            let exported = matches!(parent, AstKind::ExportDeclaration(_));
            exported || site.semantic.symbol_references(symbol).count() > 1
        });
    }
    Some(ReturnType {
        text: site.file.slice(span.start, span.end).to_string(),
        named,
        shared,
    })
}

fn parameters(site: &Site, params: &FormalParameters) -> Vec<Parameter> {
    let text = |span: oxc_span::Span| site.file.slice(span.start, span.end).to_string();
    let mut listed: Vec<Parameter> = params
        .items
        .iter()
        .map(|item| Parameter {
            tested: tested(site, &item.pattern),
            bag: item.type_annotation.as_ref().is_some_and(|written| {
                matches!(
                    written.type_annotation,
                    TSType::TSTypeReference(_) | TSType::TSTypeLiteral(_)
                )
            }) || matches!(item.initializer.as_deref(), Some(Expression::ObjectExpression(_))),
            name: text(item.pattern.span()),
            optional: item.optional || item.initializer.is_some(),
            rest: false,
        })
        .collect();
    if let Some(rest) = &params.rest {
        let name = text(rest.rest.argument.span());
        listed.push(Parameter {
            name,
            optional: true,
            rest: true,
            tested: false,
            bag: false,
        });
    }
    listed
}

pub(super) struct Declared<'s> {
    pub inner: Option<SymbolId>,
    asynchronous: bool,
    pub name: String,
    pub symbol: Option<SymbolId>,
    pub node: NodeId,
    pub params: Vec<Parameter>,
    pub annotation: Option<&'s TSTypeAnnotation<'s>>,
    /// Where the function itself starts, unless its holder states its type or it is a generator.
    body: Option<u32>,
    shaped: bool,
    generics: Vec<String>,
}

pub(super) fn declared<'a>(site: &Site<'_, 'a>, node: NodeId) -> Option<Declared<'a>> {
    match site.kind(node) {
        AstKind::Function(function) if function.body.is_some() => {
            let parent = site.kind(site.semantic.nodes().parent_id(node));
            let anonymous = matches!(parent, AstKind::ExportDefaultDeclaration(_));
            if !anonymous && !function.is_declaration() {
                return None;
            }
            let id = function.id.as_ref();
            Some(Declared {
                name: id.map_or_else(|| "default".to_string(), |id| id.name.to_string()),
                symbol: id.and_then(|id| id.symbol_id.get()),
                inner: None,
                asynchronous: function.r#async,
                node,
                params: parameters(site, &function.params),
                annotation: function.return_type.as_deref(),
                body: (!function.generator).then_some(function.span.start),
                shaped: false,
                generics: result::generics(function.type_parameters.as_deref()),
            })
        }
        AstKind::VariableDeclarator(declarator) => {
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                return None;
            };
            let mut inner = None;
            let (params, annotation, asynchronous, body, generics) =
                match declarator.init.as_ref()?.get_inner_expression() {
                    Expression::ArrowFunctionExpression(it) => {
                        let generics = result::generics(it.type_parameters.as_deref());
                        (
                            &it.params,
                            it.return_type.as_deref(),
                            it.r#async,
                            Some(it.span.start),
                            generics,
                        )
                    }
                    Expression::FunctionExpression(it) => {
                        inner = it.id.as_ref().and_then(|id| id.symbol_id.get());
                        let generics = result::generics(it.type_parameters.as_deref());
                        let body = (!it.generator).then_some(it.span.start);
                        (&it.params, it.return_type.as_deref(), it.r#async, body, generics)
                    }
                    _ => return None,
                };
            let cast = matches!(
                declarator.init.as_ref()?.without_parentheses(),
                Expression::TSAsExpression(_) | Expression::TSSatisfiesExpression(_) | Expression::TSTypeAssertion(_)
            );
            let shaped = declarator.type_annotation.is_some() || cast;
            let body = body.filter(|_| !shaped);
            let params = parameters(site, params);
            let name = id.name.to_string();
            let symbol = id.symbol_id.get();
            Some(Declared {
                inner,
                asynchronous,
                name,
                symbol,
                node,
                params,
                annotation,
                body,
                shaped,
                generics,
            })
        }
        _ => None,
    }
}

pub(super) fn used(site: &Site, node: NodeId) -> Option<Found> {
    let (child, parent) = site.up(node);
    let span = site.kind(child).span();
    match site.kind(parent) {
        AstKind::CallExpression(call) if call.callee.span() == span => {
            Some(Found::Call(Box::new(site.call(parent, call)), false))
        }
        AstKind::ExportSpecifier(_) | AstKind::ExportNamedDeclaration(_) => None,
        AstKind::ExportDefaultDeclaration(_) => None,
        _ => Some(Found::Value("used as a value")),
    }
}

fn in_namespace(site: &Site, node: NodeId) -> bool {
    let mut ancestors = site.semantic.nodes().ancestor_ids(node);
    ancestors.any(|ancestor| matches!(site.kind(ancestor), AstKind::TSNamespaceDeclaration(_)))
}

fn refuse(function: &mut Function, reason: &str) {
    function.incomplete.get_or_insert_with(|| reason.to_string());
}

/// Whether a body reads `arguments`, so that the place of each parameter matters.
fn reads_arguments(site: &Site, node: NodeId) -> bool {
    let span = site.kind(node).span();
    let unresolved = site.semantic.scoping().root_unresolved_references();
    unresolved
        .iter()
        .filter(|(name, _)| name.as_str() == "arguments")
        .any(|(_, references)| {
            references.iter().any(|reference| {
                let used = site.semantic.scoping().get_reference(*reference).node_id();
                span.contains_inclusive(site.kind(used).span())
            })
        })
}

pub(super) fn function(site: &Site, returns: &Returns, found: Declared) -> Function {
    let promised = |written: &ReturnType| written.text.starts_with("Promise");
    let return_type = return_type(site, found.annotation);
    let asynchronous = found.asynchronous || return_type.as_ref().is_some_and(promised);
    let built = found
        .body
        .and_then(|start| returns.built(start, found.annotation, &found.generics, &found.params));
    let mut function = Function {
        result: built,
        shaped: found.shaped || reads_arguments(site, found.node),
        file: site.relative.to_string(),
        line: site.line(site.kind(found.node).span()),
        name: found.name,
        exported: false,
        params: found.params,
        return_type,
        asynchronous,
        incomplete: None,
        calls: Vec::new(),
    };
    if in_namespace(site, found.node) {
        refuse(&mut function, "declared in a namespace");
    }
    let Some(symbol) = found.symbol else { return function };
    if !site.semantic.scoping().symbol_redeclarations(symbol).is_empty() {
        refuse(&mut function, "declared more than once");
    }
    let inner = found
        .inner
        .into_iter()
        .flat_map(|inner| site.semantic.symbol_references(inner));
    for reference in site.semantic.symbol_references(symbol).chain(inner) {
        let reason = if reference.is_write() {
            "reassigned"
        } else if !reference.is_value() {
            "used as a type"
        } else {
            match used(site, reference.node_id()) {
                Some(Found::Call(call, _)) => {
                    function.calls.push(*call);
                    continue;
                }
                Some(Found::Value(reason)) => reason,
                None => continue,
            }
        };
        refuse(&mut function, reason);
    }
    function
}
