mod plugins;

use super::Bundler;
use super::names::Source;
use crate::typescript::resolve::{Modules, with_side_parsed};
use crate::typescript::support::nodes::Nodes;
use oxc_ast::AstKind;
use oxc_ast::ast::{AssignmentTarget, Expression, ObjectPropertyKind};
use oxc_semantic::SymbolId;
use std::collections::HashSet;
use std::path::Path;

/// Vite plugins that put variables of their own choosing into the browser code.
const INJECTING: [&str; 6] = [
    "dotenv-webpack",
    "vite-plugin-environment",
    "vite-plugin-env",
    "vite-plugin-env-compatible",
    "@import-meta-env/unplugin",
    "next-runtime-dotenv",
];

/// What the bundler's config puts into browser code.
#[derive(Default)]
pub struct Settings {
    named: HashSet<String>,
    /// `process` or `process.env` is defined for browser code.
    pub provides_process: bool,
    /// The config takes names from somewhere it does not show, so the app is not judged.
    pub is_unreadable: bool,
    pub prefixes: Vec<String>,
}

impl Settings {
    pub fn provides(&self, name: &str, source: Source) -> bool {
        let prefix = match source {
            Source::Process => "process.env.",
            Source::ImportMeta => "import.meta.env.",
        };
        self.named.contains(name) || self.named.contains(&format!("{prefix}{name}"))
    }
}

fn is_local(specifier: &str) -> bool {
    specifier.starts_with('.')
}

struct Reader<'b> {
    nodes: Nodes<'b>,
    bundler: Bundler,
    settings: Settings,
}

impl<'b> Reader<'b> {
    /// The expression, or what the constant it names is set to.
    fn resolved(&self, expression: &'b Expression<'b>) -> &'b Expression<'b> {
        match expression.get_inner_expression() {
            Expression::Identifier(identifier) => self.nodes.initializer(identifier).unwrap_or(expression),
            other => other,
        }
    }

    fn name(&mut self, key: &str) {
        match key {
            "process" | "process.env" => self.settings.provides_process = true,
            "import.meta" | "import.meta.env" => self.settings.is_unreadable = true,
            _ => {
                self.settings.named.insert(key.to_string());
            }
        }
    }

    /// The keys of an object that names variables, such as `env` and `define`.
    fn object(&mut self, expression: &'b Expression<'b>, depth: usize) {
        let Expression::ObjectExpression(object) = self.resolved(expression).get_inner_expression() else {
            self.settings.is_unreadable = true;
            return;
        };
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    match property.key.static_name().as_ref().and_then(|key| key.as_str()) {
                        Some(key) => self.name(key),
                        None => self.settings.is_unreadable = true,
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) if depth < 3 => self.object(&spread.argument, depth + 1),
                ObjectPropertyKind::SpreadProperty(_) => self.settings.is_unreadable = true,
            }
        }
    }

    fn prefixes(&mut self, expression: &'b Expression<'b>) {
        let value = self.resolved(expression);
        let listed = match value.get_inner_expression() {
            Expression::ArrayExpression(list) => list
                .elements
                .iter()
                .map(|each| each.as_expression().and_then(literal))
                .collect(),
            other => literal(other).map(|one| vec![one]),
        };
        match listed {
            Some(prefixes) => self.settings.prefixes = prefixes,
            None => self.settings.is_unreadable = true,
        }
    }

    /// The module that a name is taken from.
    fn source(&self, symbol: SymbolId) -> Option<&'b str> {
        let declared = self.nodes.semantic.scoping().symbol_declaration(symbol);
        match self.nodes.semantic.nodes().kind(declared) {
            AstKind::ImportSpecifier(_) | AstKind::ImportDefaultSpecifier(_) | AstKind::ImportNamespaceSpecifier(_) => {
                match self.nodes.semantic.nodes().parent_kind(declared) {
                    AstKind::ImportDeclaration(import) => import.source.value.as_str(),
                    _ => None,
                }
            }
            AstKind::VariableDeclarator(declarator) => match declarator.init.as_ref()?.get_inner_expression() {
                Expression::CallExpression(call) => call.common_js_require()?.value.as_str(),
                _ => None,
            },
            _ => None,
        }
    }

    /// The expression comes from another file of the project.
    fn is_taken(&self, expression: &Expression) -> bool {
        let Expression::Identifier(identifier) = expression.get_inner_expression() else {
            return false;
        };
        self.nodes
            .symbol(identifier)
            .and_then(|symbol| self.source(symbol))
            .is_some_and(is_local)
    }

    fn is_required_local(expression: &Expression) -> bool {
        matches!(expression.get_inner_expression(), Expression::CallExpression(call)
            if call.common_js_require().is_some_and(|source| is_local(source.value.as_str().unwrap_or_default())))
    }

    /// The whole config, or the wrapper around it, comes from another file.
    fn exported(&mut self, expression: &Expression) {
        let wrapped = match expression.get_inner_expression() {
            Expression::CallExpression(call) => {
                let mut callee = call.callee.get_inner_expression();
                while let Expression::CallExpression(inner) = callee {
                    callee = inner.callee.get_inner_expression();
                }
                self.is_taken(callee) || Self::is_required_local(callee)
            }
            _ => false,
        };
        if wrapped || self.is_taken(expression) || Self::is_required_local(expression) {
            self.settings.is_unreadable = true;
        }
    }

    fn assignment(&mut self, left: &AssignmentTarget, right: &'b Expression<'b>) {
        let AssignmentTarget::StaticMemberExpression(member) = left else {
            if let AssignmentTarget::ComputedMemberExpression(member) = left
                && matches!(member.object.get_inner_expression(), Expression::StaticMemberExpression(owner)
                    if matches!(owner.property.name.as_str(), "env" | "define"))
            {
                self.settings.is_unreadable = true;
            }
            return;
        };
        let owner = match member.object.get_inner_expression() {
            Expression::Identifier(identifier) => identifier.name.as_str(),
            Expression::StaticMemberExpression(owner) => owner.property.name.as_str(),
            _ => "",
        };
        let property = member.property.name.as_str();
        if matches!(owner, "env" | "define")
            && !matches!(member.object.get_inner_expression(), Expression::Identifier(_))
        {
            self.name(property);
        } else if matches!(property, "env" | "define") && owner != "process" {
            self.object(right, 0);
        } else if owner == "module" && property == "exports" {
            self.exported(right);
        }
    }

    fn read(mut self) -> Settings {
        let kinds: Vec<AstKind<'b>> = self
            .nodes
            .semantic
            .nodes()
            .iter()
            .map(oxc_semantic::AstNode::kind)
            .collect();
        for kind in kinds {
            match kind {
                AstKind::ObjectProperty(property) => {
                    match property.key.static_name().as_ref().and_then(|key| key.as_str()) {
                        Some(key) if key.starts_with("process.env") || key.starts_with("import.meta.env") => {
                            self.name(key);
                        }
                        Some("env") if self.bundler == Bundler::Next => self.object(&property.value, 0),
                        Some("define") => self.object(&property.value, 0),
                        Some("envPrefix") if self.bundler == Bundler::Vite => self.prefixes(&property.value),
                        _ => {}
                    }
                }
                AstKind::SpreadElement(spread) if self.is_taken(&spread.argument) => self.settings.is_unreadable = true,
                AstKind::CallExpression(call) => self.plugin(&call.callee, &call.arguments),
                AstKind::NewExpression(new) => self.plugin(&new.callee, &new.arguments),
                AstKind::AssignmentExpression(write) => self.assignment(&write.left, &write.right),
                AstKind::ExportDefaultDeclaration(export) => {
                    if let Some(expression) = export.declaration.as_expression() {
                        self.exported(expression);
                    }
                }
                AstKind::ImportDeclaration(import)
                    if import
                        .source
                        .value
                        .as_str()
                        .is_some_and(|source| INJECTING.contains(&source)) =>
                {
                    self.settings.is_unreadable = true;
                }
                _ => {}
            }
            if let AstKind::CallExpression(call) = kind
                && call
                    .common_js_require()
                    .is_some_and(|source| INJECTING.contains(&source.value.as_str().unwrap_or_default()))
            {
                self.settings.is_unreadable = true;
            }
        }
        if self.bundler == Bundler::ReactScripts {
            let local = self.nodes.semantic.nodes().iter().any(|node| match node.kind() {
                AstKind::CallExpression(call) => call
                    .common_js_require()
                    .is_some_and(|source| is_local(source.value.as_str().unwrap_or_default())),
                AstKind::ImportDeclaration(import) => import.source.value.as_str().is_some_and(is_local),
                _ => false,
            });
            self.settings.is_unreadable |= local;
        }
        self.settings
    }
}

/// A plugin of the project's own, in a file that the config imports, sets the prefix or puts variables in.
fn is_set_by_own_plugin(file: &Path) -> bool {
    let sources = Modules::shared().sources(file);
    let files = sources
        .iter()
        .filter(|source| is_local(source))
        .filter_map(|source| Modules::shared().followed(source, file));
    let signs = [
        "envPrefix",
        "import.meta.env",
        "define:",
        "'process.env",
        "\"process.env",
    ];
    files
        .filter_map(|file| crate::engine::encoding::read_typescript(file).ok())
        .any(|text| signs.iter().any(|sign| text.contains(sign)))
}

/// A config that does not parse says nothing about what it puts into the browser.
pub fn read(file: &Path, text: &str, bundler: Bundler) -> Settings {
    let settings = with_side_parsed(&file.to_string_lossy(), text, |parsed| {
        Reader {
            nodes: Nodes::of(parsed.program),
            bundler,
            settings: Settings::default(),
        }
        .read()
    });
    let mut settings = settings.unwrap_or_else(|| Settings {
        is_unreadable: true,
        ..Settings::default()
    });
    settings.is_unreadable |= bundler == Bundler::Vite && is_set_by_own_plugin(file);
    settings
}

pub fn literal(expression: &Expression) -> Option<String> {
    match expression.get_inner_expression() {
        Expression::StringLiteral(literal) => literal.value.as_str().map(String::from),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            template.quasis.first().map(|quasi| quasi.value.raw.to_string())
        }
        _ => None,
    }
}
