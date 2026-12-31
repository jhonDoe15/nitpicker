//! `handleCallExpression` of `typescript/visitors/calls.ts` and the visitors knip adds to it: the bun shell
//! (`script-visitors.ts`) and the knex client (`plugins/knex/visitors/clientCall.ts`). A `child_process` call names a
//! script to read or a file that becomes an entry.
use super::declarators::required_by;
use super::{Collector, DEFAULT, How, element_expression, string_value};
use crate::typescript::knip::resolve::Found;
use crate::typescript::knip::unused_exports::imports::{Phase, Site};
use crate::typescript::knip::unused_files::calls_of_files::{file_of_call, file_of_url};
use oxc_ast::ast::{
    Argument, ArrowFunctionExpression, BindingPattern, CallExpression, Expression, ImportDeclaration,
    ImportDeclarationSpecifier, ModuleExportName, NewExpression, ObjectPropertyKind, PropertyKey,
    TaggedTemplateExpression, TemplateLiteral, VariableDeclarator,
};
use oxc_span::GetSpan;
use std::collections::{HashMap, HashSet};

/// knip's `SCRIPT_INTERPOLATION`.
const INTERPOLATION: &str = "$__knip__";
const KNEX: &str = "knex";

/// The local names of the modules whose calls name files.
#[derive(Default)]
pub(super) struct Callers {
    processes: HashSet<String>,
    methods: HashMap<String, String>,
    joins: bool,
    resolves: bool,
    modules: bool,
    threads: bool,
    knex: HashSet<String>,
    knex_named: HashSet<String>,
}

impl Callers {
    /// The `module` and `worker_threads` parts of the loop over `staticImports`.
    pub(super) fn module(&mut self, specifier: &str) {
        self.modules |= matches!(specifier, "node:module" | "module");
        self.threads |= matches!(specifier, "node:worker_threads" | "worker_threads");
    }

    /// The `child_process` and `path` parts of the loop over `staticImports`.
    pub(super) fn import(&mut self, specifier: &str, entry: &ImportDeclarationSpecifier) {
        let is_process = matches!(specifier, "node:child_process" | "child_process");
        let is_path = matches!(specifier, "node:path" | "path");
        match entry {
            ImportDeclarationSpecifier::ImportSpecifier(it) => {
                let (imported, local) = (super::export_name(&it.imported), it.local.name.to_string());
                if is_path && imported == local {
                    self.joins |= imported == "join";
                    self.resolves |= imported == "resolve";
                }
                if is_process {
                    self.methods.insert(local, imported);
                }
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(it) if is_process => {
                self.processes.insert(it.local.name.to_string());
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(it) if is_process => {
                self.processes.insert(it.local.name.to_string());
            }
            _ => {}
        }
    }

    /// `getChildProcessMethod`.
    fn process_method(&self, callee: &Expression) -> Option<String> {
        match callee {
            Expression::Identifier(name) => self.methods.get(name.name.as_str()).cloned(),
            Expression::StaticMemberExpression(member) => match &member.object {
                Expression::Identifier(object) if self.processes.contains(object.name.as_str()) => {
                    Some(member.property.name.to_string())
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// `extractInlineDirnamePath`: the file `path.join(__dirname, 'a', 'b.js')` names.
    fn inline_path(&self, argument: &Argument) -> Option<String> {
        let Argument::CallExpression(call) = argument else {
            return None;
        };
        let is_helper = match &call.callee {
            Expression::StaticMemberExpression(member) => {
                let is_path = matches!(&member.object, Expression::Identifier(object) if object.name == "path");
                is_path && matches!(member.property.name.as_str(), "join" | "resolve")
            }
            Expression::Identifier(callee) => {
                (callee.name == "join" && self.joins) || (callee.name == "resolve" && self.resolves)
            }
            _ => false,
        };
        let (first, rest) = call
            .arguments
            .split_first()
            .filter(|(_, rest)| is_helper && !rest.is_empty())?;
        if !matches!(first, Argument::Identifier(name) if name.name == "__dirname") {
            return None;
        }
        let parts: Option<Vec<String>> = rest.iter().map(|part| string_value(part.as_expression()?)).collect();
        let mut joined = parts?.join("/");
        while joined.contains("//") {
            joined = joined.replace("//", "/");
        }
        Some(if joined.starts_with(['.', '/']) {
            joined
        } else {
            format!("./{joined}")
        })
    }
}

impl Collector<'_> {
    pub(super) fn call(&mut self, call: &CallExpression) {
        if let Some((specifier, at)) = required_by(call) {
            let site = Site::new(at, false, Phase::Walk);
            return self.add_import(&specifier, Some(DEFAULT), None, None, How::Plain, site);
        }
        if let Some(named) = file_of_call(call, self.callers.modules) {
            return self.add_entry(&named.specifier, Site::new(named.at, false, Phase::Walk));
        }
        if self.process_call(call) {
            return;
        }
        if let Expression::StaticMemberExpression(member) = &call.callee
            && matches!(&member.object, Expression::Identifier(object) if object.name == "Object")
            && matches!(
                member.property.name.as_str(),
                "keys" | "values" | "entries" | "getOwnPropertyNames"
            )
        {
            for argument in &call.arguments {
                let Argument::Identifier(name) = argument else { continue };
                let name = name.name.to_string();
                if self.is_namespace(&name) {
                    self.add_opaque(&name);
                } else {
                    self.add_ref(&name, name.clone());
                    self.add_enumerated(&name);
                }
            }
            return;
        }
        for argument in &call.arguments {
            match argument {
                Argument::Identifier(_) => self.mark_if_namespace(argument.to_expression()),
                Argument::ArrowFunctionExpression(arrow) if arrow.is_expression() => self.loader(arrow),
                Argument::ArrayExpression(array) => {
                    for expression in array.elements.iter().filter_map(element_expression) {
                        self.mark_if_namespace(expression);
                    }
                }
                Argument::ObjectExpression(object) => {
                    for property in &object.properties {
                        match property {
                            ObjectPropertyKind::ObjectProperty(it) if !it.computed => self.mark_if_namespace(&it.value),
                            ObjectPropertyKind::SpreadProperty(it) => self.mark_if_namespace(&it.argument),
                            ObjectPropertyKind::ObjectProperty(_) => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn mark_if_namespace(&mut self, expression: &Expression) {
        if let Expression::Identifier(name) = expression
            && self.is_namespace(name.name.as_str())
        {
            self.add_ref(name.name.as_str(), name.name.to_string());
        }
    }

    /// `() => import('./x')` passed to a call: a loader import of the default export.
    fn loader(&mut self, arrow: &ArrowFunctionExpression) {
        let Some(body) = arrow.get_expression() else { return };
        let body = match body {
            Expression::AwaitExpression(waited) => &waited.argument,
            other => other,
        };
        if let Expression::ImportExpression(import) = body
            && let Some(specifier) = string_value(&import.source)
        {
            self.handled_imports.insert(import.span.start);
            let site = Site::new(import.source.span().start, false, Phase::Walk);
            self.add_import(&specifier, None, None, None, How::Loader, site);
        }
    }

    /// The `child_process` part; `true` when knip reads nothing more from the call.
    fn process_call(&mut self, call: &CallExpression) -> bool {
        let Some(first) = call.arguments.first() else {
            return false;
        };
        let Some(method) = self.callers.process_method(&call.callee) else {
            return false;
        };
        if matches!(method.as_str(), "exec" | "execSync") {
            let command = match first {
                Argument::TemplateLiteral(template) if !template.expressions.is_empty() => Some(script_of(template)),
                _ => first.as_expression().and_then(string_value),
            };
            self.facts.scripts.extend(command.filter(|command| !command.is_empty()));
            return true;
        }
        if !matches!(
            method.as_str(),
            "fork" | "spawn" | "spawnSync" | "execFile" | "execFileSync"
        ) {
            return false;
        }
        if let Some(specifier) = self.callers.inline_path(first) {
            self.add_entry(&specifier, Site::new(first.span().start, false, Phase::Walk));
            return true;
        }
        let script = if method == "fork" {
            None
        } else {
            safe_script(first, call.arguments.get(1))
        };
        let is_script = script.is_some();
        self.facts.scripts.extend(script);
        is_script
    }

    /// An import with `IMPORT_FLAGS.ENTRY`.
    pub(super) fn add_entry(&mut self, specifier: &str, site: Site) {
        self.facts.entries.extend(self.target(specifier));
        self.add_import(specifier, None, None, None, How::Plain, site);
    }

    /// An import with `IMPORT_FLAGS.OPTIONAL`: a name that stands for nothing is no missing import.
    pub(super) fn add_optional_import(&mut self, specifier: &str, site: Site) {
        if !matches!(self.modules.resolve(specifier, self.file), Found::Nothing) {
            self.add_import(specifier, None, None, None, How::Plain, site);
        }
    }

    /// `handleNewExpression`.
    pub(super) fn new_call(&mut self, new: &NewExpression) {
        if let Some(named) = file_of_url(new) {
            let site = Site::new(named.at, false, Phase::Walk);
            self.facts.entries.extend(self.target(&named.specifier));
            return self.add_optional_import(&named.specifier, site);
        }
        let is_worker = matches!(&new.callee, Expression::Identifier(callee) if callee.name == "Worker");
        if let Some(first) = new.arguments.first()
            && self.callers.threads
            && is_worker
            && let Some(specifier) = self.callers.inline_path(first)
        {
            self.add_entry(&specifier, Site::new(first.span().start, false, Phase::Walk));
        }
    }

    /// `createBunShellVisitor`.
    pub(super) fn shell(&mut self, tagged: &TaggedTemplateExpression) {
        if matches!(&tagged.tag, Expression::Identifier(tag) if tag.name == "$") {
            let script = script_of(&tagged.quasi);
            self.facts
                .scripts
                .extend(Some(script).filter(|script| !script.is_empty()));
        }
    }

    pub(super) fn knex_import(&mut self, import: &ImportDeclaration) {
        if import.source.value.as_str() != Some(KNEX) {
            return;
        }
        for entry in import.specifiers.iter().flatten() {
            match entry {
                ImportDeclarationSpecifier::ImportDefaultSpecifier(it) => {
                    self.callers.knex.insert(it.local.name.to_string());
                }
                ImportDeclarationSpecifier::ImportSpecifier(it) => {
                    if matches!(&it.imported, ModuleExportName::IdentifierName(name) if name.name == KNEX) {
                        self.callers.knex_named.insert(it.local.name.to_string());
                    }
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => {}
            }
        }
    }

    pub(super) fn knex_declarator(&mut self, declarator: &VariableDeclarator) {
        let Some(Expression::CallExpression(call)) = &declarator.init else {
            return;
        };
        let is_require = matches!(&call.callee, Expression::Identifier(callee) if callee.name == "require");
        let named = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .and_then(string_value);
        if !is_require || named.as_deref() != Some(KNEX) {
            return;
        }
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                self.callers.knex.insert(id.name.to_string());
            }
            BindingPattern::ObjectPattern(pattern) => {
                for property in &pattern.properties {
                    let is_knex = super::declarators::identifier_key(&property.key).as_deref() == Some(KNEX);
                    if let (true, BindingPattern::BindingIdentifier(id)) = (is_knex, &property.value) {
                        self.callers.knex_named.insert(id.name.to_string());
                    }
                }
            }
            _ => {}
        }
    }

    /// `knex({ client: 'pg' })` imports the packages of the client.
    pub(super) fn knex_call(&mut self, call: &CallExpression) {
        let Some(Argument::ObjectExpression(options)) = call.arguments.first() else {
            return;
        };
        let callers = &self.callers;
        let is_default = |name: &str| callers.knex.contains(name);
        let is_knex = match &call.callee {
            Expression::Identifier(callee) => {
                is_default(callee.name.as_str()) || callers.knex_named.contains(callee.name.as_str())
            }
            Expression::StaticMemberExpression(member) => {
                let of_knex = matches!(&member.object, Expression::Identifier(it) if is_default(it.name.as_str()));
                of_knex && member.property.name == KNEX
            }
            _ => false,
        };
        let client = options.properties.iter().find_map(|property| match property {
            ObjectPropertyKind::ObjectProperty(it) => match &it.key {
                PropertyKey::StaticIdentifier(key) if key.name == "client" => Some(&it.value),
                _ => None,
            },
            ObjectPropertyKind::SpreadProperty(_) => None,
        });
        let Some(client) = client.filter(|_| is_knex).and_then(string_value) else {
            return;
        };
        for package in client_packages(&client.to_lowercase()) {
            let site = Site::new(options.span.start, false, Phase::Walk);
            self.add_import(package, None, None, None, How::Plain, site);
        }
    }
}

/// `clientToPackages` of `plugins/knex/helpers.ts`.
fn client_packages(client: &str) -> &'static [&'static str] {
    match client {
        "pg" | "postgres" | "postgresql" | "cockroachdb" | "redshift" => &["pg"],
        "mysql" => &["mysql", "mysql2"],
        "mysql2" => &["mysql2"],
        "sqlite3" => &["sqlite3"],
        "better-sqlite3" => &["better-sqlite3"],
        "mssql" | "tedious" => &["tedious"],
        "oracledb" | "oracle" => &["oracledb"],
        _ => &[],
    }
}

/// `getScriptFromTemplate`.
fn script_of(template: &TemplateLiteral) -> String {
    let parts: Vec<&str> = template.quasis.iter().map(|quasi| quasi.value.raw.as_str()).collect();
    parts.join(INTERPOLATION)
}

/// `getSafeScriptFromArgs`: the program and its literal arguments as one command.
fn safe_script(program: &Argument, arguments: Option<&Argument>) -> Option<String> {
    let mut parts = vec![
        program
            .as_expression()
            .and_then(string_value)
            .filter(|text| is_safe(text))?,
    ];
    if let Some(Argument::ArrayExpression(list)) = arguments {
        let literals = list
            .elements
            .iter()
            .filter_map(element_expression)
            .filter_map(string_value);
        parts.extend(literals.filter(|text| is_safe(text)));
    }
    Some(parts.join(" "))
}

/// `SAFE_SCRIPT_ARG`.
fn is_safe(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_@.,:/=+~-".contains(c))
}
