use super::Listing;
use crate::helpers::{Declared, Reexport, Source, Traits, Visibility};
use crate::typescript::structure::reuse::definitions::{self, Declared as Top};
use crate::typescript::structure::reuse::{FileFacts, file_facts};
use crate::typescript::{ParsedFile, with_tokens};
use oxc_ast::ast::{BindingPattern, ClassElement, Expression, Function, TSType, TSTypeName};
use oxc_span::GetSpan;
use std::collections::HashMap;

const EXTENSIONS: &[&str] = &["ts", "tsx", "mts", "cts", "js", "jsx", "mjs", "cjs"];
const SWAPPED: &[(&str, &str)] = &[(".js", ".ts"), (".jsx", ".tsx"), (".mjs", ".mts"), (".cjs", ".cts")];

fn joined(folder: &str, specifier: &str) -> Option<String> {
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    Some(parts.join("/"))
}

pub fn resolve(listing: &Listing, from: &str, specifier: &str) -> Option<String> {
    let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
    let base = joined(folder, specifier)?;
    let swapped =
        SWAPPED.iter().filter_map(|(written, real)| base.strip_suffix(written).map(|stem| format!("{stem}{real}")));
    let extended = EXTENSIONS.iter().map(|extension| format!("{base}.{extension}"));
    let indexed = EXTENSIONS.iter().map(|extension| format!("{base}/index.{extension}"));
    std::iter::once(base.clone())
        .chain(swapped)
        .chain(extended)
        .chain(indexed)
        .find(|candidate| listing.files.contains(candidate.as_str()))
}

fn relative(specifier: &str) -> bool {
    specifier == "." || specifier == ".." || specifier.starts_with("./") || specifier.starts_with("../")
}

fn test_file(name: &str) -> bool {
    let folders = ["/test/", "/tests/", "/__tests__/", "/__mocks__/", "/e2e/", "/fixtures/"];
    let rooted = format!("/{name}");
    [".test.", ".spec.", ".stories."].iter().any(|mark| name.contains(mark))
        || folders.iter().any(|folder| rooted.contains(folder))
}

fn guard(function_result: Option<&TSType>, text: &str) -> Option<String> {
    let TSType::TSTypePredicate(predicate) = function_result? else { return None };
    let span = predicate.span();
    Some(text[span.start as usize..span.end as usize].split(" is ").nth(1).unwrap_or("asserts").to_string())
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
        let exported_as = self.exported.get(unit.split('.').next().unwrap_or(&unit)).cloned().unwrap_or_default();
        let visibility = if exported_as.is_empty() { Visibility::File } else { Visibility::Public };
        let line = self.file.lines.line(start);
        let owner = unit.rsplit_once('.').map(|(owner, _)| owner.to_string());
        self.declared.push(Declared { unit, line, name: name.to_string(), visibility, exported_as, owner, traits });
    }

    fn traits(&self, generic: bool, is_async: bool, result: Option<&TSType>) -> Traits {
        Traits {
            test: test_file(self.name),
            generated: self.file.text.lines().take(5).any(|line| line.contains("@generated")),
            generic,
            is_async,
            guard: guard(result, self.file.text),
            ..Traits::default()
        }
    }

    fn function(&mut self, unit: String, name: &str, function: &Function, start: u32) {
        let result = function.return_type.as_deref().map(|written| &written.type_annotation);
        let traits = self.traits(function.type_parameters.is_some(), function.r#async, result);
        self.add(unit, name, start, traits);
    }

    fn value(&mut self, name: &str, value: &Expression, start: u32) {
        match value {
            Expression::ArrowFunctionExpression(arrow) => {
                let result = arrow.return_type.as_deref().map(|written| &written.type_annotation);
                let traits = self.traits(arrow.type_parameters.is_some(), arrow.r#async, result);
                self.add(name.to_string(), name, start, traits);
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
                    let BindingPattern::BindingIdentifier(id) = &declarator.id else { continue };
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
                    let ClassElement::MethodDefinition(method) = element else { continue };
                    let Some(name) = method.key.static_name().and_then(|name| name.as_str().map(String::from)) else {
                        continue;
                    };
                    if method.r#static {
                        let unit = format!("{holder}.{name}");
                        self.function(unit, &name, &method.value, method.span.start);
                    }
                }
            }
            _ => {}
        }
    }
}

fn exported_names(file: &ParsedFile, facts: &FileFacts) -> HashMap<String, Vec<String>> {
    let mut found: HashMap<String, Vec<String>> = HashMap::new();
    for top in definitions::tops(file).into_iter().filter(|top| top.exported) {
        let names: Vec<String> = match &top.declared {
            Top::Function(function) => function.id.iter().map(|id| id.name.to_string()).collect(),
            Top::Class(class) => class.id.iter().map(|id| id.name.to_string()).collect(),
            Top::Variable(variables) => variables
                .declarations
                .iter()
                .flat_map(|declarator| declarator.id.get_binding_identifiers())
                .map(|id| id.name.to_string())
                .collect(),
            _ => Vec::new(),
        };
        for name in names {
            let exported = if top.is_default { "default".to_string() } else { name.clone() };
            found.entry(name).or_default().push(exported);
        }
    }
    for local in &facts.exports.locals {
        found.entry(local.local.clone()).or_default().push(local.exported.clone());
    }
    found
}

fn link(listing: &Listing, source: &mut Source, facts: &FileFacts) {
    let name = source.file.clone();
    let mut target = |specifier: &str, value: bool| {
        let resolved = relative(specifier).then(|| resolve(listing, &name, specifier)).flatten();
        if let Some(found) = &resolved
            && value
        {
            source.imports.insert(found.clone());
        }
        if relative(specifier) && resolved.is_some() {
            let written = specifier.rsplit('/').next().unwrap_or_default();
            let suffix = written.rsplit_once('.').map(|(_, suffix)| suffix);
            let suffix = suffix.filter(|suffix| EXTENSIONS.contains(suffix)).unwrap_or_default();
            source.suffix = Some(suffix.to_string());
        }
        let aliased = !relative(specifier) && listing.modules.aliased(&name, specifier);
        source.unresolved |= value && ((relative(specifier) && resolved.is_none()) || aliased);
        resolved.unwrap_or_else(|| specifier.to_string())
    };
    for import in &facts.imports {
        let value = !import.type_only
            && !(import.default_name.is_none()
                && import.named.iter().all(|one| one.type_only)
                && import.namespace_name.is_none());
        let from = target(&import.specifier, value);
        let entries = import
            .default_name
            .iter()
            .map(|local| (local, "default"))
            .chain(import.namespace_name.iter().map(|local| (local, "*")))
            .chain(import.named.iter().map(|named| (&named.local, named.imported.as_str())));
        for (local, imported) in entries {
            source.origins.insert(local.clone(), format!("{from}#{imported}"));
        }
    }
    for reexport in &facts.exports.reexports {
        let found = target(&reexport.specifier, true);
        let names = (!reexport.star)
            .then(|| reexport.names.iter().map(|one| (one.imported.clone(), one.exported.clone())).collect());
        source.reexports.push(Reexport { target: found, names });
    }
    for namespace in &facts.exports.namespaces {
        target(&namespace.specifier, true);
    }
}

pub fn read(listing: &Listing, name: &str, text: &str) -> Result<Source, String> {
    let path = listing.project.join(name);
    with_tokens(&path.to_string_lossy(), text, |file| {
        if file.panicked || !file.errors.is_empty() {
            return Err(file.errors.first().cloned().unwrap_or_else(|| "unparsed".to_string()));
        }
        let mut facts = file_facts(file, name);
        let mut source = Source { file: name.to_string(), text: text.to_string(), ..Source::default() };
        link(listing, &mut source, &facts);
        for definition in &facts.definitions {
            source.origins.entry(definition.name.clone()).or_insert_with(|| format!("{name}#{}", definition.name));
        }
        let mut found = Found { file, name, exported: exported_names(file, &facts), declared: Vec::new() };
        for top in definitions::tops(file) {
            found.top(&top.declared, top.span.0);
        }
        let mut units: HashMap<String, _> =
            std::mem::take(&mut facts.near_duplicate_units).into_iter().map(|unit| (unit.name.clone(), unit)).collect();
        source.units =
            found.declared.into_iter().filter_map(|declared| Some((units.remove(&declared.unit)?, declared))).collect();
        source.others = units.into_values().collect();
        source.others.sort_by_key(|unit| unit.start);
        Ok(source)
    })
}
