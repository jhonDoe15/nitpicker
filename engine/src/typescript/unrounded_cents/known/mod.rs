pub mod client;
pub mod schema;

use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, with_side_parsed};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{Expression, ImportDeclarationSpecifier};
use oxc_span::GetSpan;
use schema::Whole;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Default)]
pub struct Exports {
    clients: HashMap<String, &'static str>,
    rounding: HashSet<String>,
    hundreds: HashSet<String>,
    whole: Whole,
}

#[derive(Default)]
pub struct Known {
    clients: HashMap<String, &'static str>,
    components: HashMap<String, &'static str>,
    packages: client::Imported,
    rounding: HashSet<String>,
    hundreds: HashSet<String>,
    whole: Whole,
}

fn exports(nodes: &Nodes) -> Exports {
    let mut found = Exports { whole: schema::whole(nodes), ..Exports::default() };
    let imported = client::packages(nodes);
    for node in nodes.semantic.nodes().iter() {
        let AstKind::VariableDeclarator(declarator) = node.kind() else {
            if let AstKind::Function(function) = node.kind()
                && let Some(name) = &function.id
                && rounds(nodes.text(function.span))
            {
                found.rounding.insert(name.name.to_string());
            }
            continue;
        };
        let (Some(name), Some(init)) = (declarator.id.get_binding_identifier(), declarator.init.as_ref()) else {
            continue;
        };
        let name = name.name.to_string();
        match init.get_inner_expression() {
            Expression::NumericLiteral(number) if number.value == 100.0 => {
                found.hundreds.insert(name);
            }
            Expression::ArrowFunctionExpression(_) if rounds(nodes.text(init.span())) => {
                found.rounding.insert(name);
            }
            other => {
                if let Some(service) = client::of_value(other, &imported) {
                    found.clients.insert(name, service);
                }
            }
        }
    }
    found
}

fn rounds(text: &str) -> bool {
    ["Math.round(", ".toFixed(", ".toPrecision("].iter().any(|sign| text.contains(sign))
}

impl Known {
    pub fn of(parsed: &ParsedFile, nodes: &Nodes) -> Known {
        let own = exports(nodes);
        let packages = client::packages(nodes);
        let mut known = Known { whole: own.whole, packages, ..Known::default() };
        known.whole.add(schema::prisma(Path::new(parsed.path)));
        for statement in &parsed.program.body {
            let Some((source, specifiers)) = import_of(statement) else { continue };
            for (service, local) in
                specifiers.iter().filter_map(|(local, _)| Some((client::service_of(source)?, local)))
            {
                known.components.insert(local.clone(), service);
            }
            let Some(file) = Modules::shared().followed(source, Path::new(parsed.path)) else { continue };
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            let path = file.to_string_lossy().into_owned();
            let Some(found) = with_side_parsed(&path, &text, |side| exports(&Nodes::of(side.program))) else {
                continue;
            };
            for (local, name) in &specifiers {
                if let Some(service) = found.clients.get(name) {
                    known.clients.insert(local.clone(), service);
                }
                if found.rounding.contains(name) {
                    known.rounding.insert(local.clone());
                }
                if found.hundreds.contains(name) {
                    known.hundreds.insert(local.clone());
                }
            }
            known.whole.add(found.whole);
        }
        known
    }

    pub fn client(&self, name: &str) -> Option<&'static str> {
        self.clients.get(name).copied()
    }

    pub fn packages(&self) -> &client::Imported {
        &self.packages
    }

    pub fn component(&self, name: &str) -> Option<&'static str> {
        self.components.get(name).copied()
    }

    pub fn rounds(&self, name: &str) -> bool {
        self.rounding.contains(name)
    }

    pub fn is_hundred(&self, name: &str) -> bool {
        self.hundreds.contains(name)
    }

    pub fn is_whole(&self, owner: Option<&str>, field: &str) -> bool {
        self.whole.has(owner, field)
    }
}

type Named = Vec<(String, String)>;

fn import_of<'b>(statement: &'b oxc_ast::ast::Statement) -> Option<(&'b str, Named)> {
    let oxc_ast::ast::Statement::ImportDeclaration(import) = statement else { return None };
    let source = import.source.value.as_str()?;
    let names = import.specifiers.iter().flatten().filter_map(|specifier| match specifier {
        ImportDeclarationSpecifier::ImportSpecifier(each) => {
            let name = crate::typescript::row_fetches::find::export_name(&each.imported)?;
            Some((each.local.name.to_string(), name.to_string()))
        }
        ImportDeclarationSpecifier::ImportDefaultSpecifier(each) => {
            Some((each.local.name.to_string(), "default".to_string()))
        }
        ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => None,
    });
    Some((source, names.collect()))
}
