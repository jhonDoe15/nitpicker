mod exports;
mod links;
mod resolve;

use super::Listing;
use crate::helpers::{Declared, Source, Traits, Visibility};
use crate::typescript::structure::reuse::definitions::{self, Declared as Top};
use crate::typescript::structure::reuse::file_facts;
use crate::typescript::{ParsedFile, with_tokens};
use oxc_ast::ast::{
    BindingPattern, ClassElement, Expression, FormalParameters, Function, Statement, TSAccessibility, TSType,
    TSTypeName, TSTypeParameterDeclaration,
};
use oxc_span::GetSpan;
use std::collections::{HashMap, HashSet};

fn test_file(name: &str) -> bool {
    let folders = [
        "/test/",
        "/tests/",
        "/__tests__/",
        "/__mocks__/",
        "/__fixtures__/",
        "/e2e/",
        "/fixtures/",
    ];
    let rooted = format!("/{name}");
    [".test.", ".spec.", ".stories.", ".cy.", ".e2e."]
        .iter()
        .any(|mark| name.contains(mark))
        || folders.iter().any(|folder| rooted.contains(folder))
}

fn guard(function_result: Option<&TSType>, text: &str) -> Option<String> {
    let TSType::TSTypePredicate(predicate) = function_result? else {
        return None;
    };
    let span = predicate.span();
    Some(
        text[span.start as usize..span.end as usize]
            .split(" is ")
            .nth(1)
            .unwrap_or("asserts")
            .to_string(),
    )
}

fn generated(text: &str) -> bool {
    text.lines()
        .take(5)
        .any(|line| line.contains("@generated") || line.contains("DO NOT EDIT"))
}

fn framework_file(file: &ParsedFile) -> bool {
    let directives = file.program.directives.iter();
    directives
        .map(|one| one.directive.as_str())
        .any(|one| matches!(one, "use client" | "use server"))
}

fn runs_on_import(file: &ParsedFile) -> bool {
    file.program.body.iter().any(|statement| match statement {
        Statement::ExpressionStatement(one) => !matches!(one.expression, Expression::StringLiteral(_)),
        _ => false,
    })
}

fn overloaded(file: &ParsedFile) -> HashSet<String> {
    let bodiless = |top: &Top| match top {
        Top::Function(function) if function.body.is_none() => function.id.as_ref().map(|id| id.name.to_string()),
        _ => None,
    };
    definitions::tops(file)
        .iter()
        .filter_map(|top| bodiless(&top.declared))
        .collect()
}

fn is_reference(kind: &TSType) -> bool {
    matches!(kind, TSType::TSTypeReference(found) if matches!(found.type_name, TSTypeName::IdentifierReference(_)))
}

struct Found<'f> {
    file: &'f ParsedFile<'f>,
    name: &'f str,
    exported: HashMap<String, Vec<String>>,
    declared: Vec<Declared>,
}

impl Found<'_> {
    fn add(&mut self, unit: String, name: &str, start: u32, traits: Traits) {
        let exported_as = self
            .exported
            .get(unit.split('.').next().unwrap_or(&unit))
            .cloned()
            .unwrap_or_default();
        let visibility = if exported_as.is_empty() {
            Visibility::File
        } else {
            Visibility::Public
        };
        let line = self.file.lines.line(start);
        let owner = unit.rsplit_once('.').map(|(owner, _)| owner.to_string());
        let (name, extra) = (name.to_string(), String::new());
        self.declared.push(Declared {
            unit,
            line,
            name,
            visibility,
            exported_as,
            owner,
            traits,
            extra,
        });
    }

    fn traits(&self, generic: bool, is_async: bool, result: Option<&TSType>) -> Traits {
        Traits {
            test: test_file(self.name),
            generated: generated(self.file.text),
            wired: framework_file(self.file),
            generic,
            is_async,
            guard: guard(result, self.file.text),
            ..Traits::default()
        }
    }

    fn declare(&mut self, generics: Option<&TSTypeParameterDeclaration>, parameters: &FormalParameters) {
        let Some(added) = self.declared.last_mut() else { return };
        let bounds = generics.map(GetSpan::span);
        let written = bounds.map_or("", |span| &self.file.text[span.start as usize..span.end as usize]);
        let optional: Vec<bool> = parameters.items.iter().map(|parameter| parameter.optional).collect();
        added.extra = format!("{written} {optional:?}");
    }

    fn function(&mut self, unit: String, name: &str, function: &Function, start: u32) {
        let result = function.return_type.as_deref().map(|written| &written.type_annotation);
        let traits = self.traits(function.type_parameters.is_some(), function.r#async, result);
        let traits = Traits {
            generator: function.generator,
            ..traits
        };
        self.add(unit, name, start, traits);
        self.declare(function.type_parameters.as_deref(), &function.params);
    }

    fn value(&mut self, name: &str, value: &Expression, start: u32) {
        match value {
            Expression::ArrowFunctionExpression(arrow) => {
                let result = arrow.return_type.as_deref().map(|written| &written.type_annotation);
                let traits = self.traits(arrow.type_parameters.is_some(), arrow.r#async, result);
                self.add(name.to_string(), name, start, traits);
                self.declare(arrow.type_parameters.as_deref(), &arrow.params);
            }
            Expression::FunctionExpression(function) => self.function(name.to_string(), name, function, start),
            _ => {}
        }
    }

    fn top(&mut self, top: &Top, start: u32) {
        match top {
            Top::Function(function) => {
                let name = function.id.as_ref().map_or("default", |id| id.name.as_str());
                self.function(name.to_string(), name, function, start);
            }
            Top::Variable(variables) => {
                for declarator in &variables.declarations {
                    let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                        continue;
                    };
                    let Some(value) = &declarator.init else { continue };
                    let typed = declarator.type_annotation.as_deref();
                    if typed.is_none_or(|written| is_reference(&written.type_annotation)) {
                        self.value(&id.name, value, declarator.span.start);
                    }
                }
            }
            Top::Class(class) => {
                let holder = class.id.as_ref().map_or("default", |id| id.name.as_str());
                for element in &class.body.body {
                    let ClassElement::MethodDefinition(method) = element else {
                        continue;
                    };
                    let Some(name) = method
                        .key
                        .static_name()
                        .and_then(|name| name.as_str().map(String::from))
                    else {
                        continue;
                    };
                    let hidden = matches!(
                        method.accessibility,
                        Some(TSAccessibility::Private | TSAccessibility::Protected)
                    );
                    if method.r#static {
                        let unit = format!("{holder}.{name}");
                        self.function(unit, &name, &method.value, method.span.start);
                        let decorated = !method.decorators.is_empty() || !class.decorators.is_empty();
                        if let Some(added) = self.declared.last_mut() {
                            added.traits.wired |= decorated;
                        }
                        if let Some(added) = self.declared.last_mut().filter(|_| hidden) {
                            added.visibility = Visibility::File;
                            added.exported_as = Vec::new();
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

pub fn read(listing: &Listing, name: &str, text: &str) -> Result<Source, String> {
    let path = listing.project.join(name);
    with_tokens(&path.to_string_lossy(), text, |file| {
        if file.panicked || !file.errors.is_empty() {
            return Err(file.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
        }
        let mut facts = file_facts(file, name);
        let mut source = Source {
            file: name.to_string(),
            text: text.to_string(),
            language: "typescript",
            test: test_file(name),
            ..Source::default()
        };
        let semantic = file.semantic();
        let scoping = semantic.scoping();
        for symbol in scoping.iter_bindings_in(scoping.root_scope_id()) {
            let bound = scoping.symbol_name(symbol);
            source.origins.insert(bound.to_string(), format!("{name}#{bound}"));
        }
        let erased = exports::erased(file);
        links::link(listing, file, &mut source, &facts, &erased);
        let exported = exports::names(file, &facts, &erased);
        source.exported = exported.values().flatten().cloned().collect();
        let mut found = Found {
            file,
            name,
            exported,
            declared: Vec::new(),
        };
        for top in definitions::tops(file) {
            found.top(&top.declared, top.span.0);
        }
        let overloads = overloaded(file);
        found
            .declared
            .iter_mut()
            .for_each(|one| one.traits.wired |= overloads.contains(&one.name));
        source.runs = runs_on_import(file);
        let mut units: HashMap<String, _> = std::mem::take(&mut facts.near_duplicate_units)
            .into_iter()
            .map(|unit| (unit.name.clone(), unit))
            .collect();
        source.units = found
            .declared
            .into_iter()
            .filter_map(|declared| Some((units.remove(&declared.unit)?, declared)))
            .collect();
        source.others = units.into_values().collect();
        source.others.sort_by_key(|unit| unit.start);
        Ok(source)
    })
}
