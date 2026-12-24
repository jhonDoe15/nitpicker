mod calls;
pub mod flow;

use super::declared::Schema;
use super::mentions::{is_component, is_script, is_test, words};
use super::repository::{File, Repository};
use flow::{DEFAULT, Flow, Passed};
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, ImportDeclaration, ImportDeclarationSpecifier, Statement};
use oxc_semantic::SemanticBuilder;
use rayon::prelude::*;
use std::collections::BTreeSet;

#[derive(Default)]
struct Uses {
    handed_on: bool,
    names: BTreeSet<String>,
    passed: BTreeSet<Passed>,
    passes_on: bool,
}

struct Exported<'s> {
    schema: &'s Schema,
    names: BTreeSet<String>,
    modules: BTreeSet<String>,
}

fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let ends = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"];
    let cut = ends.iter().find_map(|end| name.strip_suffix(end)).unwrap_or(name);
    &path[..path.len() - name.len() + cut.len()]
}

fn module(path: &str) -> &str {
    let stem = stem(path);
    stem.strip_suffix("/index").unwrap_or(stem)
}

fn joined(from: &str, specifier: &str) -> String {
    let mut folders: Vec<&str> = from.split('/').collect();
    folders.pop();
    for part in specifier.split('/') {
        match part {
            "." | "" => {}
            ".." => {
                folders.pop();
            }
            _ => folders.push(part),
        }
    }
    folders.join("/")
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl Exported<'_> {
    fn comes_from(&self, repository: &Repository, file: &str, specifier: &str) -> bool {
        if specifier.starts_with('.') {
            return self.modules.contains(module(&joined(file, specifier)));
        }
        let package = repository.package_name(&self.schema.file);
        let outside = !package.is_empty() && (specifier == package || specifier.starts_with(&format!("{package}/")));
        let within = repository.share_package(file, &self.schema.file);
        outside || (within && self.modules.iter().any(|module| last(module) == last(self::module(specifier))))
    }

    fn imported(&self, import: &ImportDeclaration, flow: &mut Flow) {
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    if self.names.contains(named.imported.name().as_str()) {
                        flow.symbol(named.local.symbol_id());
                    }
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(named) => {
                    if self.names.contains(DEFAULT) {
                        flow.symbol(named.local.symbol_id());
                    }
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(named) => {
                    self.namespace(named.local.name.as_str(), flow);
                }
            }
        }
    }

    fn namespace(&self, local: &str, flow: &mut Flow) {
        let text = flow.file.text;
        for (at, word) in words(text).filter(|(_, word)| *word == local) {
            let rest = &text[at + word.len()..];
            let member = rest.strip_prefix('.').and_then(|rest| words(rest).next()).map(|(_, name)| name);
            let handed_on = member.is_some_and(|name| {
                self.names.contains(name) && !rest[1 + name.len()..].starts_with(['.', '?', '!'])
            });
            flow.handed_on |= handed_on || rest.starts_with([',', ')']);
        }
    }

    fn script(&self, repository: &Repository, file: &File) -> Uses {
        crate::typescript::with_parsed(&file.path, &file.text, |parsed| {
            if parsed.panicked || !parsed.errors.is_empty() {
                return Uses { handed_on: true, ..Uses::default() };
            }
            let semantic = SemanticBuilder::new().with_build_nodes(true).build(parsed.program).semantic;
            let mut flow = Flow::new(parsed, &semantic);
            let mut passes_on = false;
            for statement in &parsed.program.body {
                match statement {
                    Statement::ImportDeclaration(import)
                        if self.comes_from(repository, &file.path, import.source.value.as_str().unwrap_or_default()) =>
                    {
                        self.imported(import, &mut flow);
                    }
                    Statement::ExportFromDeclaration(export)
                        if self.comes_from(repository, &file.path, export.source.value.as_str().unwrap_or_default()) =>
                    {
                        for specifier in &export.specifiers {
                            if self.names.contains(specifier.local.name().as_str()) {
                                flow.names.insert(specifier.exported.name().to_string());
                            }
                        }
                    }
                    Statement::ExportAllDeclaration(export)
                        if self.comes_from(repository, &file.path, export.source.value.as_str().unwrap_or_default()) =>
                    {
                        flow.handed_on |= export.exported.is_some();
                        passes_on = true;
                    }
                    _ => {}
                }
            }
            for node in semantic.nodes().iter() {
                if let AstKind::ImportExpression(import) = node.kind() {
                    let Expression::StringLiteral(source) = &import.source else { continue };
                    if self.comes_from(repository, &file.path, source.value.as_str().unwrap_or_default()) {
                        flow.loaded(node.id(), &self.names);
                    }
                }
            }
            passes_on |= !flow.names.is_empty();
            Uses { handed_on: flow.handed_on, names: flow.names, passed: flow.passed, passes_on }
        })
    }

    fn component(&self, file: &File) -> bool {
        words(&file.text).any(|(at, word)| {
            let rest = &file.text[at + word.len()..];
            let line = file.text[..at].rsplit('\n').next().unwrap_or_default();
            self.names.contains(word) && !line.contains("import") && !rest.starts_with(['.', '?', '!'])
        })
    }

    fn mentions(&self, file: &File) -> bool {
        self.names.iter().any(|name| {
            name == DEFAULT || file.text.match_indices(name.as_str()).next().is_some()
        }) || self.modules.iter().any(|module| file.text.contains(last(module)))
    }
}

pub fn handed_on(repository: &Repository, schema: &Schema) -> bool {
    if schema.handed_on {
        return true;
    }
    let mut passed = schema.passed.clone();
    let mut exported =
        Exported { schema, names: schema.names.clone(), modules: BTreeSet::from([module(&schema.file).to_string()]) };
    loop {
        let read: Vec<_> = repository
            .files
            .par_iter()
            .filter(|file| file.path != schema.file && !is_test(&file.path) && exported.mentions(file))
            .map(|file| {
                let found = match () {
                    () if is_component(&file.path) => Uses { handed_on: exported.component(file), ..Uses::default() },
                    () if is_script(&file.path) => exported.script(repository, file),
                    () => Uses::default(),
                };
                (file, found)
            })
            .collect();
        let before = (exported.names.len(), exported.modules.len());
        for (file, uses) in read {
            passed.extend(uses.passed);
            if uses.handed_on {
                return true;
            }
            exported.names.extend(uses.names);
            if uses.passes_on {
                exported.modules.insert(module(&file.path).to_string());
            }
        }
        if before == (exported.names.len(), exported.modules.len()) {
            return calls::hand_on(repository, passed);
        }
    }
}
