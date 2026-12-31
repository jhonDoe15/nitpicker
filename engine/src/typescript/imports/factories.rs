//! The bindings the compiler counts as used beyond plain value references, and the references it does not count.
use crate::typescript::ParsedFile;
use oxc_ast::ast::{Class, Function, IdentifierReference, ImportDeclaration, ImportDeclarationSpecifier};
use oxc_ast::ast::{Declaration, ExportDeclaration, TSImportEqualsDeclaration, TSModuleReference};
use oxc_ast::ast::{Expression, JSXAttributeItem, JSXAttributeName, ObjectPropertyKind};
use oxc_ast::ast::{JSXElementName, JSXOpeningElement, JSXOpeningFragment, PropertyDefinition};
use oxc_ast::ast::{TSEnumDeclaration, TSExternalModuleDeclaration, TSGlobalDeclaration, TSMethodSignature};
use oxc_ast::ast::{TSNamespaceDeclaration, TSPropertySignature, VariableDeclaration};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Semantic;
use oxc_syntax::reference::ReferenceId;
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use oxc_syntax::symbol::SymbolId;
use std::cell::Cell;
use std::collections::{HashMap, HashSet};

const ALIAS_DEPTH: u32 = 16;

/// The bindings the compiler counts as used beyond value references: the `React` that JSX elements and fragments
/// reach, and the names in computed keys of type members, which it reads as values. References in an ambient
/// (`declare`) context are no uses at all.
pub(super) struct Factories<'s, 'a> {
    semantic: &'s Semantic<'a>,
    used: HashSet<SymbolId>,
    ambient_reads: HashSet<ReferenceId>,
    alias_reads: HashMap<ReferenceId, SymbolId>,
    scopes: Vec<ScopeId>,
    in_key: bool,
    ambient: u32,
    alias: Option<SymbolId>,
    exporting: bool,
    reached: bool,
    tags: HashSet<&'a str>,
}

impl<'s, 'a> Factories<'s, 'a> {
    pub(super) fn of(semantic: &'s Semantic<'a>, parsed: &ParsedFile<'a>) -> Self {
        let root = semantic.scoping().root_scope_id();
        let mut factories = Self {
            semantic,
            used: HashSet::new(),
            ambient_reads: HashSet::new(),
            alias_reads: HashMap::new(),
            scopes: vec![root],
            in_key: false,
            ambient: 0,
            alias: None,
            exporting: false,
            reached: false,
            tags: HashSet::new(),
        };
        factories.visit_program(parsed.program);
        factories
    }

    /// Counts bindings as used that the compiler reads from somewhere other than a value reference.
    pub(super) fn keep(&mut self, symbols: Vec<SymbolId>) {
        self.used.extend(symbols);
    }

    /// Whether the compiler keeps the import: it has no bindings, or a binding has a use outside an ambient context.
    pub(super) fn emits(&self, import: &ImportDeclaration) -> bool {
        let Some(specifiers) = &import.specifiers else {
            return true;
        };
        if import.import_kind.is_type() {
            return false;
        }
        specifiers.iter().any(|specifier| {
            let local = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) if named.import_kind.is_type() => return false,
                ImportDeclarationSpecifier::ImportSpecifier(named) => &named.local,
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => &default.local,
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => &namespace.local,
            };
            local.symbol_id.get().is_some_and(|symbol| self.is_used(symbol, 0))
        })
    }

    /// Whether a value outside ambient code uses the binding.
    pub(super) fn uses(&self, symbol: SymbolId) -> bool {
        self.is_used(symbol, 0)
    }

    /// A use outside ambient code, where a use inside `import X = A.B` counts only when `X` itself is used.
    fn is_used(&self, symbol: SymbolId, depth: u32) -> bool {
        let scoping = self.semantic.scoping();
        self.used.contains(&symbol)
            || scoping.get_resolved_reference_ids(symbol).iter().any(|id| {
                let flags = scoping.get_reference(*id).flags();
                let value = !self.ambient_reads.contains(id) && (flags.is_read() || flags.is_write());
                let alias_used = |alias: &SymbolId| depth < ALIAS_DEPTH && self.is_used(*alias, depth + 1);
                value && self.alias_reads.get(id).is_none_or(alias_used)
            })
    }

    /// Why the engine cannot tell which bindings JSX uses, if it cannot: a lowercase tag named like an import, which
    /// the compiler counts as a use of it, or a declaration named `React` other than an import, which the compiler
    /// passes over when it is not a value.
    pub(super) fn jsx_refusal(&self) -> Option<&'static str> {
        let scoping = self.semantic.scoping();
        let root = scoping.root_scope_id();
        let import = |name: &str| {
            scoping
                .get_binding(root, name.into())
                .is_some_and(|symbol| scoping.symbol_flags(symbol).is_import())
        };
        if self.tags.iter().any(|name| import(name)) {
            return Some("a lowercase JSX tag named like an import");
        }
        let declared = |symbol| scoping.symbol_name(symbol) == "React" && !scoping.symbol_flags(symbol).is_import();
        (self.reached && scoping.symbol_ids().any(declared)).then_some("a declaration named React that JSX may reach")
    }

    fn ambient_if(&mut self, declare: bool, walk: impl FnOnce(&mut Self)) {
        self.ambient += u32::from(declare);
        walk(self);
        self.ambient -= u32::from(declare);
    }

    fn reach(&mut self) {
        self.reached = true;
        let Some(&scope) = self.scopes.last() else { return };
        if let Some(symbol) = self.semantic.scoping().find_binding(scope, "React".into()) {
            self.used.insert(symbol);
        }
    }
}

impl<'a> Visit<'a> for Factories<'_, 'a> {
    fn visit_jsx_opening_element(&mut self, it: &JSXOpeningElement<'a>) {
        if let JSXElementName::Identifier(tag) = &it.name {
            self.tags.insert(tag.name.as_str());
        }
        self.reach();
        walk::walk_jsx_opening_element(self, it);
    }

    fn visit_ts_property_signature(&mut self, it: &TSPropertySignature<'a>) {
        self.in_key = it.computed;
        self.visit_property_key(&it.key);
        self.in_key = false;
        if let Some(annotation) = &it.type_annotation {
            self.visit_ts_type_annotation(annotation);
        }
    }

    fn visit_ts_method_signature(&mut self, it: &TSMethodSignature<'a>) {
        self.in_key = it.computed;
        self.visit_property_key(&it.key);
        self.in_key = false;
        walk::walk_ts_method_signature(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        let Some(id) = it.reference_id.get() else { return };
        if let Some(alias) = self.alias {
            self.alias_reads.insert(id, alias);
        }
        if self.ambient > 0 {
            self.ambient_reads.insert(id);
        } else if let Some(symbol) = self
            .semantic
            .scoping()
            .get_reference(id)
            .symbol_id()
            .filter(|_| self.in_key)
        {
            self.used.insert(symbol);
        }
    }

    fn visit_export_declaration(&mut self, it: &ExportDeclaration<'a>) {
        self.exporting = matches!(it.declaration, Declaration::TSImportEqualsDeclaration(_));
        walk::walk_export_declaration(self, it);
        self.exporting = false;
    }

    fn visit_ts_import_equals_declaration(&mut self, it: &TSImportEqualsDeclaration<'a>) {
        let entity = !matches!(it.module_reference, TSModuleReference::ExternalModuleReference(_));
        let alias = it.id.symbol_id.get().filter(|_| entity && !self.exporting);
        let outer = std::mem::replace(&mut self.alias, alias);
        walk::walk_ts_import_equals_declaration(self, it);
        self.alias = outer;
    }

    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        self.ambient_if(it.declare, |this| walk::walk_variable_declaration(this, it));
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        self.ambient_if(it.declare, |this| walk::walk_function(this, it, flags));
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        self.ambient_if(it.declare, |this| walk::walk_class(this, it));
    }

    fn visit_property_definition(&mut self, it: &PropertyDefinition<'a>) {
        self.ambient_if(it.declare && it.decorators.is_empty(), |this| walk::walk_property_definition(this, it));
    }

    fn visit_ts_enum_declaration(&mut self, it: &TSEnumDeclaration<'a>) {
        self.ambient_if(it.declare, |this| walk::walk_ts_enum_declaration(this, it));
    }

    fn visit_ts_namespace_declaration(&mut self, it: &TSNamespaceDeclaration<'a>) {
        self.ambient_if(it.declare, |this| walk::walk_ts_namespace_declaration(this, it));
    }

    fn visit_ts_external_module_declaration(&mut self, it: &TSExternalModuleDeclaration<'a>) {
        self.ambient_if(true, |this| walk::walk_ts_external_module_declaration(this, it));
    }

    fn visit_ts_global_declaration(&mut self, it: &TSGlobalDeclaration<'a>) {
        self.ambient_if(true, |this| walk::walk_ts_global_declaration(this, it));
    }

    fn visit_jsx_opening_fragment(&mut self, _: &JSXOpeningFragment) {
        self.reach();
    }

    fn enter_scope(&mut self, _: ScopeFlags, scope: &Cell<Option<ScopeId>>) {
        let current = self.scopes.last().copied();
        self.scopes.extend(scope.get().or(current));
    }

    fn leave_scope(&mut self) {
        self.scopes.pop();
    }
}

/// The modules the automatic JSX transform imports: the source for an element whose `key` comes after a props spread,
/// which the compiler builds with `createElement`, and the runtime for every other element and for fragments.
#[derive(Default)]
pub(super) struct JsxImports {
    pub runtime: bool,
    pub source: bool,
}

impl JsxImports {
    pub(super) fn of(program: &oxc_ast::ast::Program) -> Self {
        let mut imports = Self::default();
        imports.visit_program(program);
        imports
    }
}

fn spreads_props(item: &JSXAttributeItem) -> bool {
    let JSXAttributeItem::SpreadAttribute(spread) = item else {
        return false;
    };
    match spread.argument.without_parentheses() {
        Expression::ObjectExpression(object) => object
            .properties
            .iter()
            .any(|property| matches!(property, ObjectPropertyKind::SpreadProperty(_))),
        _ => true,
    }
}

fn is_key(item: &JSXAttributeItem) -> bool {
    matches!(item, JSXAttributeItem::Attribute(attribute)
        if matches!(&attribute.name, JSXAttributeName::Identifier(name) if name.name == "key"))
}

fn key_after_spread(element: &JSXOpeningElement) -> bool {
    let mut spread = false;
    for item in &element.attributes {
        if spreads_props(item) {
            spread = true;
        } else if spread && is_key(item) {
            return true;
        }
    }
    false
}

impl<'a> Visit<'a> for JsxImports {
    fn visit_jsx_opening_element(&mut self, it: &JSXOpeningElement<'a>) {
        if key_after_spread(it) {
            self.source = true;
        } else {
            self.runtime = true;
        }
        walk::walk_jsx_opening_element(self, it);
    }

    fn visit_jsx_opening_fragment(&mut self, _: &JSXOpeningFragment) {
        self.runtime = true;
    }
}
