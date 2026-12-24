use super::flow::{Flow, Passed};
use crate::stated::settings::mentions::is_script;
use crate::stated::settings::repository::{File, Repository};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, FormalParameters, PropertyKey};
use oxc_semantic::{Semantic, SemanticBuilder};
use rayon::prelude::*;
use std::collections::BTreeSet;

const DECLARES: [&str; 3] = ["function ", "const ", "let "];

fn declares(text: &str, name: &str) -> bool {
    DECLARES.iter().any(|form| {
        text.match_indices(&format!("{form}{name}")).any(|(at, found)| {
            !text[at + found.len()..].starts_with(|next: char| next.is_alphanumeric() || next == '_' || next == '$')
        })
    })
}

fn declared<'a>(semantic: &Semantic<'a>, name: &str) -> Vec<&'a FormalParameters<'a>> {
    let mut found = Vec::new();
    for node in semantic.nodes().iter() {
        match node.kind() {
            AstKind::Function(function) if function.id.as_ref().is_some_and(|id| id.name == name) => {
                found.push(&*function.params);
            }
            AstKind::VariableDeclarator(declarator)
                if declarator.id.get_identifier_name().is_some_and(|declared| declared == name) =>
            {
                match declarator.init.as_ref().map(Expression::get_inner_expression) {
                    Some(Expression::ArrowFunctionExpression(arrow)) => found.push(&*arrow.params),
                    Some(Expression::FunctionExpression(function)) => found.push(&*function.params),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    found
}

fn received<'a>(flow: &mut Flow<'_, 'a>, parameters: &'a FormalParameters<'a>, passed: &Passed) {
    let Some(parameter) = parameters.items.get(passed.at) else {
        flow.handed_on |= parameters.rest.is_some();
        return;
    };
    let Some(property) = &passed.property else {
        flow.pattern(&parameter.pattern);
        return;
    };
    match &parameter.pattern {
        BindingPattern::ObjectPattern(object) => {
            flow.handed_on |= object.rest.is_some();
            for bound in &object.properties {
                if matches!(&bound.key, PropertyKey::StaticIdentifier(id) if id.name == property.as_str()) {
                    flow.pattern(&bound.value);
                }
            }
        }
        BindingPattern::BindingIdentifier(id) => flow.member(id.symbol_id(), property),
        _ => flow.handed_on = true,
    }
}

fn follow(file: &File, passed: &Passed) -> (bool, bool, BTreeSet<Passed>) {
    crate::typescript::with_parsed(&file.path, &file.text, |parsed| {
        if parsed.panicked || !parsed.errors.is_empty() {
            return (true, true, BTreeSet::new());
        }
        let semantic = SemanticBuilder::new().with_build_nodes(true).build(parsed.program).semantic;
        let mut flow = Flow::new(parsed, &semantic);
        let functions = declared(&semantic, &passed.callee);
        for parameters in &functions {
            received(&mut flow, parameters, passed);
        }
        (!functions.is_empty(), flow.handed_on || !flow.names.is_empty(), flow.passed)
    })
}

pub fn hand_on(repository: &Repository, first: BTreeSet<Passed>) -> bool {
    let (mut waiting, mut known): (Vec<Passed>, BTreeSet<Passed>) = (first.iter().cloned().collect(), first);
    while let Some(passed) = waiting.pop() {
        let read: Vec<_> = repository
            .files
            .par_iter()
            .filter(|file| is_script(&file.path) && declares(&file.text, &passed.callee))
            .map(|file| follow(file, &passed))
            .collect();
        if !read.iter().any(|(found, _, _)| *found) || read.iter().any(|(_, handed_on, _)| *handed_on) {
            return true;
        }
        let next = read.into_iter().flat_map(|(_, _, passed)| passed);
        waiting.extend(next.filter(|passed| known.insert(passed.clone())));
    }
    false
}
