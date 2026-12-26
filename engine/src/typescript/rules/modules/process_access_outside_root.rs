//! `no-process-access-outside-composition-root`: environment variables are read, and the process is exited, only
//! in the composition root (or, for `process.exit`, inside a main guard). The reads are followed through
//! destructuring, imports from `node:process` and re-exports.
use super::no_production_console::exported_name;
use super::process_globals::mentions_entry_point;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::composition_root::is_composition_root;
use crate::typescript::rules::support::estree::{expression_id, member, parent, wrapper_top};
use crate::typescript::rules::support::globals::{is_process_module, is_process_value};
use oxc_ast::AstKind;
use oxc_ast::ast::{BindingPattern, Expression, ImportDeclarationSpecifier, PropertyKey};
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};
use regex::Regex;
use std::sync::LazyLock;

const RULE: &str = "no-process-access-outside-composition-root";
const ENV_MESSAGE: &str = "Read environment variables only in the composition root: parse the environment once with a zod schema there and pass the typed config down as a parameter. An exception fits only when this module is a config loader or a script.";
const EXIT_MESSAGE: &str = "process.exit stops the whole process from inside library code. Return a result or throw an Error subclass, and call process.exit only in the composition root or a main guard (`if (import.meta.main)`). An exception fits only when this module is an entry script.";
static BUNDLER_REPLACED_VARIABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:NODE_ENV|(?:NEXT_PUBLIC|EXPO_PUBLIC|REACT_APP)_[A-Za-z0-9_]+)$").expect("pattern")
});

struct Options {
    test_setup: bool,
    allow_import_meta_env: bool,
    allow_bundler_env: bool,
}

struct State<'c, 'a, 's> {
    context: &'c Context<'a, 's>,
    options: Options,
    /// The `if` statements whose test mentions an entry point, as source ranges.
    guards: Vec<(u32, u32)>,
    found: Vec<(Span, &'static str)>,
}

fn is_process_member(name: &str) -> bool {
    matches!(name, "env" | "exit")
}

/// `keyText`: the identifier of a plain key, or a string literal in brackets.
fn key_text(key: &PropertyKey, computed: bool) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(name) if !computed => Some(name.name.to_string()),
        PropertyKey::StringLiteral(literal) if computed => literal.value.as_str().map(String::from),
        _ => None,
    }
}

/// `propertyText` of a member access.
fn property_text(kind: AstKind) -> Option<String> {
    match kind {
        AstKind::StaticMemberExpression(access) => Some(access.property.name.to_string()),
        AstKind::ComputedMemberExpression(access) => match access.expression.without_parentheses() {
            Expression::StringLiteral(literal) => literal.value.as_str().map(String::from),
            _ => None,
        },
        _ => None,
    }
}

fn is_named(expression: &Expression, name: &str) -> bool {
    matches!(expression.without_parentheses(), Expression::Identifier(identifier) if identifier.name == name)
}

impl<'a> State<'_, 'a, '_> {
    /// `insideMainGuard`: any ancestor `if` with an entry point in its test, so its `else` counts too.
    fn inside_main_guard(&self, span: Span) -> bool {
        self.guards
            .iter()
            .any(|(start, end)| *start <= span.start && span.end <= *end)
    }

    fn report(&mut self, span: Span, member: &str) {
        self.found
            .push((span, if member == "env" { ENV_MESSAGE } else { EXIT_MESSAGE }));
    }

    /// `isBundlerReplaced`: the access is the object of `.NODE_ENV` or of a public build variable.
    fn is_bundler_replaced(&self, access_id: NodeId) -> bool {
        let above = parent(self.context, access_id);
        let Some(outer) = member(above.kind()) else {
            return false;
        };
        expression_id(outer.object) == access_id
            && property_text(above.kind()).is_some_and(|variable| BUNDLER_REPLACED_VARIABLE.is_match(&variable))
    }

    fn is_test_write(&self, id: NodeId) -> bool {
        if !self.options.test_setup {
            return false;
        }
        let top = wrapper_top(self.context, id);
        let above = parent(self.context, top);
        let Some(variable) = member(above.kind()) else {
            return false;
        };
        if expression_id(variable.object) != top {
            return false;
        }
        let target = wrapper_top(self.context, above.id());
        matches!(parent(self.context, target).kind(), AstKind::AssignmentExpression(write)
            if write.operator == oxc_syntax::operator::AssignmentOperator::Assign
                && write.left.span() == self.context.semantic.nodes().kind(target).span())
    }

    /// `isEnvAccess`.
    fn is_env_access(&self, kind: AstKind<'a>, owner_is_process: bool) -> bool {
        let Some(access) = member(kind) else { return false };
        if property_text(kind).as_deref() != Some("env") {
            return false;
        }
        let object = access.object.without_parentheses();
        let import_meta = matches!(object, Expression::ImportMeta(_) | Expression::NewTarget(_));
        if !(import_meta || is_named(object, "Deno") || owner_is_process) {
            return false;
        }
        if (import_meta && self.options.allow_import_meta_env) || (owner_is_process && self.is_test_write(access.id)) {
            return false;
        }
        !(self.options.allow_bundler_env && is_named(object, "process") && self.is_bundler_replaced(access.id))
    }

    fn check_member(&mut self, kind: AstKind<'a>, owner_is_process: bool) {
        let Some(access) = member(kind) else { return };
        if self.is_env_access(kind, owner_is_process) {
            self.report(access.span, "env");
        } else if owner_is_process
            && property_text(kind).as_deref() == Some("exit")
            && !self.inside_main_guard(access.span)
        {
            self.report(access.span, "exit");
        }
    }

    fn owns_process(&self, kind: AstKind<'a>) -> bool {
        let named = property_text(kind).is_some_and(|name| is_process_member(&name));
        named && member(kind).is_some_and(|access| is_process_value(self.context, access.object))
    }

    /// The references that read the variable.
    fn reads(&self, symbol: Option<SymbolId>) -> Vec<NodeId> {
        let Some(symbol) = symbol else { return Vec::new() };
        let scoping = self.context.semantic.scoping();
        scoping
            .get_resolved_reference_ids(symbol)
            .iter()
            .map(|reference| scoping.get_reference(*reference))
            .filter(|reference| reference.is_read())
            .map(oxc_semantic::Reference::node_id)
            .collect()
    }

    fn check_member_binding(&mut self, member: &str, site: Span, reads: Option<Vec<NodeId>>) {
        let spans: Vec<Span> = match reads {
            Some(reads) => reads
                .into_iter()
                .filter(|read| member != "env" || !self.is_test_write(*read))
                .map(|read| self.context.semantic.nodes().kind(read).span())
                .collect(),
            None => vec![site],
        };
        let reported: Vec<Span> = spans
            .into_iter()
            .filter(|span| member == "env" || !self.inside_main_guard(*span))
            .collect();
        for span in reported {
            self.report(span, member);
        }
    }

    fn check_rest_reads(&mut self, rest: Option<SymbolId>) {
        for read in self.reads(rest) {
            let top = wrapper_top(self.context, read);
            let above = parent(self.context, top);
            if member(above.kind()).is_some_and(|access| expression_id(access.object) == top) {
                self.check_member(above.kind(), true);
            }
        }
    }

    fn check_declarator(&mut self, kind: AstKind<'a>) {
        let AstKind::VariableDeclarator(declarator) = kind else {
            return;
        };
        let Some(init) = declarator.init.as_ref() else { return };
        let BindingPattern::ObjectPattern(pattern) = &declarator.id else {
            return;
        };
        if !is_process_value(self.context, init) {
            return;
        }
        for property in &pattern.properties {
            let Some(name) = key_text(&property.key, property.computed).filter(|name| is_process_member(name)) else {
                continue;
            };
            let local = match &property.value {
                BindingPattern::BindingIdentifier(identifier) => Some(identifier),
                BindingPattern::AssignmentPattern(with_default) => match &with_default.left {
                    BindingPattern::BindingIdentifier(identifier) => Some(identifier),
                    _ => None,
                },
                _ => None,
            };
            let reads = local.map(|identifier| self.reads(identifier.symbol_id.get()));
            self.check_member_binding(&name, property.span, reads);
        }
        if let Some(BindingPattern::BindingIdentifier(rest)) = pattern.rest.as_ref().map(|rest| &rest.argument) {
            self.check_rest_reads(rest.symbol_id.get());
        }
    }

    fn check_import(&mut self, kind: AstKind<'a>) {
        let AstKind::ImportDeclaration(import) = kind else {
            return;
        };
        if !import.source.value.as_str().is_some_and(is_process_module) {
            return;
        }
        for specifier in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(named) = specifier else {
                continue;
            };
            let Some(name) = exported_name(&named.imported).filter(|name| is_process_member(name)) else {
                continue;
            };
            let reads = self.reads(named.local.symbol_id.get());
            self.check_member_binding(name, named.span, Some(reads));
        }
    }

    fn check_reexport(&mut self, kind: AstKind<'a>) {
        let AstKind::ExportFromDeclaration(export) = kind else {
            return;
        };
        if !export.source.value.as_str().is_some_and(is_process_module) || export.export_kind.is_type() {
            return;
        }
        for specifier in export
            .specifiers
            .iter()
            .filter(|specifier| !specifier.export_kind.is_type())
        {
            if let Some(name) = exported_name(&specifier.local).filter(|name| is_process_member(name)) {
                self.report(specifier.span, name);
            }
        }
    }
}

pub fn check(context: &mut Context) {
    let Some((view, _)) = context.estree else { return };
    if is_composition_root(context, RULE) {
        return;
    }
    let setting = |name: &str| context.setting(&format!("{RULE}.{name}")) == Some("true");
    let options = Options {
        test_setup: setting("test-setup"),
        allow_import_meta_env: setting("allow-import-meta-env"),
        allow_bundler_env: setting("allow-bundler-env"),
    };
    let guards = view
        .nodes()
        .filter(|node| node.is("IfStatement") && node.node("test").is_some_and(mentions_entry_point))
        .map(|node| (node.start(), node.end()))
        .collect();
    let mut state = State {
        context,
        options,
        guards,
        found: Vec::new(),
    };
    for node in context.semantic.nodes().iter() {
        let kind = node.kind();
        state.check_import(kind);
        state.check_reexport(kind);
        state.check_declarator(kind);
        if member(kind).is_some() {
            let owner = state.owns_process(kind);
            state.check_member(kind, owner);
        }
    }
    let found = state.found;
    for (span, message) in found {
        context.report_range(RULE, span.start, Some(span.end), message.to_string());
    }
}
