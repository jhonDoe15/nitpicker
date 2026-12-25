mod calls;
pub mod flow;
mod index;

use super::declared::Schema;
use super::mentions::{is_component, is_script, is_test_or_story, words};
use super::repository::{File, Repository};
use crate::stated::lists::{joined, stem};
use flow::{DEFAULT, Flow, Passed};
use oxc_ast::AstKind;
use oxc_ast::ast::{
    CallExpression, Expression, ImportDeclaration, ImportDeclarationSpecifier, Statement, StringLiteral,
};
use oxc_semantic::SemanticBuilder;
use rayon::prelude::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Schema,
    Unresolved,
    Elsewhere,
}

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

fn module(path: &str) -> &str {
    let stem = stem(path);
    stem.strip_suffix("/index").unwrap_or(stem)
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

fn loads(call: &CallExpression) -> bool {
    call.arguments.len() == 1
        && match &call.callee {
            Expression::Identifier(id) => ["require", "jiti"].contains(&id.name.as_str()),
            Expression::StaticMemberExpression(member) => member.property.name == "import",
            _ => false,
        }
}

impl Exported<'_> {
    fn origin(&self, repository: &Repository, file: &str, specifier: &str) -> Origin {
        if specifier.starts_with('.') {
            let is_here = joined(file, specifier).is_some_and(|path| self.modules.contains(module(&path)));
            return if is_here { Origin::Schema } else { Origin::Elsewhere };
        }
        let package = repository.package_name(&self.schema.file);
        let outside = !package.is_empty() && (specifier == package || specifier.starts_with(&format!("{package}/")));
        let name = last(self::module(specifier)).trim_start_matches(['#', '@', '~', '$']);
        let within = repository.share_package(file, &self.schema.file);
        if outside || (within && self.modules.iter().any(|module| last(module) == name)) {
            return Origin::Schema;
        }
        let known =
            specifier.starts_with("$env/") || repository.is_own(specifier) || repository.is_dependency(specifier);
        if known { Origin::Elsewhere } else { Origin::Unresolved }
    }

    fn imported(&self, import: &ImportDeclaration, origin: Origin, flow: &mut Flow) {
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    if self.names.contains(named.imported.name().as_str()) {
                        flow.symbol(named.local.symbol_id());
                    }
                }
                _ if origin == Origin::Unresolved => {}
                ImportDeclarationSpecifier::ImportDefaultSpecifier(named) => {
                    if self.names.contains(DEFAULT) {
                        flow.symbol(named.local.symbol_id());
                    }
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(named) => {
                    for name in &self.names {
                        flow.member(named.local.symbol_id(), name);
                    }
                }
            }
        }
    }

    fn statement(&self, repository: &Repository, file: &File, statement: &Statement, flow: &mut Flow) -> bool {
        let origin =
            |source: &StringLiteral| self.origin(repository, &file.path, source.value.as_str().unwrap_or_default());
        match statement {
            Statement::ImportDeclaration(import) => match origin(&import.source) {
                Origin::Elsewhere => {}
                origin => self.imported(import, origin, flow),
            },
            Statement::ExportFromDeclaration(export) if origin(&export.source) != Origin::Elsewhere => {
                for specifier in &export.specifiers {
                    if self.names.contains(specifier.local.name().as_str()) {
                        flow.names.insert(specifier.exported.name().to_string());
                    }
                }
            }
            Statement::ExportAllDeclaration(export) if origin(&export.source) == Origin::Schema => {
                flow.handed_on |= export.exported.is_some();
                return true;
            }
            _ => {}
        }
        false
    }

    fn script(&self, repository: &Repository, file: &File) -> Uses {
        crate::typescript::with_parsed(&file.path, &file.text, |parsed| {
            if parsed.panicked || !parsed.errors.is_empty() {
                return Uses {
                    handed_on: true,
                    ..Uses::default()
                };
            }
            let semantic = SemanticBuilder::new()
                .with_build_nodes(true)
                .build(parsed.program)
                .semantic;
            let mut flow = Flow::new(&semantic);
            let mut passes_on = false;
            for statement in &parsed.program.body {
                passes_on |= self.statement(repository, file, statement, &mut flow);
            }
            for node in semantic.nodes().iter() {
                let source = match node.kind() {
                    AstKind::ImportExpression(import) => Some(&import.source),
                    AstKind::CallExpression(call) if loads(call) => call.arguments[0].as_expression(),
                    _ => None,
                };
                let Some(Expression::StringLiteral(source)) = source else {
                    continue;
                };
                let specifier = source.value.as_str().unwrap_or_default();
                if self.origin(repository, &file.path, specifier) == Origin::Schema {
                    flow.loaded(node.id(), &self.names);
                }
            }
            passes_on |= !flow.names.is_empty();
            Uses {
                handed_on: flow.handed_on,
                names: flow.names,
                passed: flow.passed,
                passes_on,
            }
        })
    }

    fn component(&self, file: &File) -> bool {
        let (mut locals, mut imports) = (self.names.clone(), false);
        for line in file.text.lines().filter(|line| line.trim_start().starts_with("import")) {
            let named: Vec<&str> = words(line).map(|(_, word)| word).collect();
            let source = line.rsplit(['"', '\'']).nth(1).unwrap_or_default();
            if self.modules.iter().any(|found| last(found) == last(module(source))) {
                imports = true;
                locals.extend(
                    named
                        .get(1)
                        .filter(|_| self.names.contains(DEFAULT))
                        .map(|name| (*name).to_string()),
                );
            }
            let renamed = named
                .windows(3)
                .filter(|it| it[1] == "as" && self.names.contains(it[0]));
            locals.extend(renamed.map(|it| it[2].to_string()));
        }
        (imports || !file.path.ends_with(".mdx"))
            && words(&file.text).any(|(at, word)| {
                let rest = &file.text[at + word.len()..];
                locals.contains(word)
                    && !rest.starts_with(['.', '?', '!'])
                    && !file.text[..at]
                        .rsplit('\n')
                        .next()
                        .unwrap_or_default()
                        .contains("import")
            })
    }

    fn lists_shape(&self, file: &File) -> bool {
        self.modules.iter().any(|module| file.text.contains(last(module)))
            && file.text.lines().any(|line| {
                let names = !["import", "export", "typeof"].iter().any(|word| line.contains(word));
                names && words(line).any(|(_, word)| self.schema.shapes.contains(word))
            })
    }

    fn mentions(&self, file: &File) -> bool {
        self.names
            .iter()
            .any(|name| name == DEFAULT || file.text.match_indices(name.as_str()).next().is_some())
            || self.modules.iter().any(|module| file.text.contains(last(module)))
    }
}

pub fn handed_on(repository: &Repository, schema: &Schema) -> bool {
    if schema.handed_on {
        return true;
    }
    let mut passed = schema.passed.clone();
    let mut exported = Exported {
        schema,
        names: schema.names.clone(),
        modules: BTreeSet::from([module(&schema.file).to_string()]),
    };
    let is_reader = |file: &&File| file.path != schema.file && !is_test_or_story(&file.path);
    let readers = || repository.files.par_iter().filter(is_reader);
    let shown = |file: &&File| is_script(&file.path) && exported.lists_shape(file);
    if !schema.shapes.is_empty() && readers().filter(shown).count() > 0 {
        return true;
    }
    loop {
        let read: Vec<_> = readers()
            .filter(|file| exported.mentions(file))
            .map(|file| {
                let found = match () {
                    () if is_component(&file.path) => Uses {
                        handed_on: exported.component(file),
                        ..Uses::default()
                    },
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
            return calls::reach_unknown_code(repository, passed);
        }
    }
}
