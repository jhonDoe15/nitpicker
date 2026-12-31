//! How dependency-cruiser's compiler transpile is set up, as far as it changes which module names survive it: the
//! module format the compiler writes, `verbatimModuleSyntax`, the JSX transform and the target.
mod metadata;

use crate::typescript::ParsedFile;
pub(super) use metadata::metadata_uses;
use metadata::{has_call_in_decorator, has_decorator};
use oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier;
use oxc_ast::ast::PropertyDefinitionType;
use oxc_ast::ast::{Class, ClassElement, Decorator, FormalParameter, PrivateIdentifier};
use oxc_ast::ast::{Declaration, ModuleExportName, Statement, TemplateLiteral};
use oxc_ast_visit::{Visit, walk};
use oxc_semantic::Semantic;
use oxc_span::{GetSpan, Span};

/// How the compiler writes a file, asked for as a comma list: `cjs` when it writes CommonJS (a `node16`-`nodenext`
/// module setting, for which the transpile of a `.ts` input always picks CommonJS), `verbatim` for
/// `verbatimModuleSyntax`, `tsx` when every TypeScript source is transpiled as TSX (a `jsx` setting),
/// `runtime=<module>` with `source=<module>` for the automatic JSX runtime: the module JSX imports its factories from,
/// and the one `createElement` comes from, and `fields` (every source) or `mts-fields` (`.mts` and `.cts` sources)
/// when the compiler targets ES2022 or later, and `decorators` when it targets ESNext, which leaves decorators in
/// place. `lowered` is `experimentalDecorators`, which rewrites decorators into calls, `metadata` adds
/// `emitDecoratorMetadata`, with `strict-nulls` or `loose-nulls` when the configuration says which, and
/// `legacy-decorators` marks settings under which the engine does not read a decorated file.
#[derive(Default, Clone)]
pub struct Transpile {
    pub cjs: bool,
    pub verbatim: bool,
    pub tsx: bool,
    pub automatic: Option<(String, String)>,
    pub fields: bool,
    pub mts_fields: bool,
    pub decorators: bool,
    pub legacy_decorators: bool,
    pub lowered: bool,
    pub metadata: bool,
    pub loose_nulls: Option<bool>,
}

impl Transpile {
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut transpile = Self::default();
        let (mut runtime, mut source) = (None, None);
        for part in spec.split(',').filter(|part| !part.is_empty()) {
            match part.split_once('=') {
                None if part == "cjs" => transpile.cjs = true,
                None if part == "verbatim" => transpile.verbatim = true,
                None if part == "tsx" => transpile.tsx = true,
                None if part == "fields" => transpile.fields = true,
                None if part == "mts-fields" => transpile.mts_fields = true,
                None if part == "decorators" => transpile.decorators = true,
                None if part == "legacy-decorators" => transpile.legacy_decorators = true,
                None if part == "lowered" => transpile.lowered = true,
                None if part == "metadata" => transpile.metadata = true,
                None if part == "strict-nulls" => transpile.loose_nulls = Some(false),
                None if part == "loose-nulls" => transpile.loose_nulls = Some(true),
                Some(("runtime", module)) if !module.is_empty() => runtime = Some(module.to_string()),
                Some(("source", module)) if !module.is_empty() => source = Some(module.to_string()),
                _ => return Err(format!("unknown transpile part {part}")),
            }
        }
        transpile.automatic = match (runtime, source) {
            (Some(runtime), Some(source)) => Some((runtime, source)),
            (None, None) => None,
            _ => return Err("the transpile needs both runtime= and source=".to_string()),
        };
        Ok(transpile)
    }

    /// Whether the compiler leaves class fields, private names and static blocks in the JavaScript of this file.
    pub(super) fn keeps_fields(&self, path: &str) -> bool {
        let lower = path.to_ascii_lowercase();
        self.fields || (self.mts_fields && (lower.ends_with(".mts") || lower.ends_with(".cts")))
    }
}

/// Where the first class starts that has a member the JavaScript reader of dependency-cruiser (ECMAScript 2020) cannot
/// parse once the compiler leaves it in place: a field, a parameter property (which becomes one), a private name, a
/// static block, an auto-accessor, or a decorator when `decorators` says the compiler keeps them. Its fallback parser
/// can lose what comes after.
pub(super) fn late_class_start(program: &oxc_ast::ast::Program, decorators: bool) -> Option<u32> {
    let mut found = LateClassSyntax {
        classes: Vec::new(),
        first: None,
        decorators,
    };
    found.visit_program(program);
    found.first
}

struct LateClassSyntax {
    classes: Vec<u32>,
    first: Option<u32>,
    decorators: bool,
}

impl LateClassSyntax {
    fn found(&mut self, late: bool) {
        if let Some(&start) = self.classes.last().filter(|_| late) {
            self.first = Some(self.first.map_or(start, |first| first.min(start)));
        }
    }
}

impl<'a> Visit<'a> for LateClassSyntax {
    fn visit_class(&mut self, it: &Class<'a>) {
        if !it.declare {
            self.classes.push(it.span.start);
            walk::walk_class(self, it);
            self.classes.pop();
        }
    }

    fn visit_class_element(&mut self, it: &ClassElement<'a>) {
        let late = match it {
            ClassElement::PropertyDefinition(property) => {
                !property.declare && property.r#type != PropertyDefinitionType::TSAbstractPropertyDefinition
            }
            ClassElement::StaticBlock(_) | ClassElement::AccessorProperty(_) => true,
            _ => false,
        };
        self.found(late);
        walk::walk_class_element(self, it);
    }

    fn visit_decorator(&mut self, it: &Decorator<'a>) {
        self.found(self.decorators);
        walk::walk_decorator(self, it);
    }

    fn visit_private_identifier(&mut self, _: &PrivateIdentifier<'a>) {
        self.found(true);
    }

    fn visit_formal_parameter(&mut self, it: &FormalParameter<'a>) {
        self.found(it.has_modifier());
        walk::walk_formal_parameter(self, it);
    }
}

/// Why the engine cannot follow the compiler on this file, if it cannot: a value import declared again, an import or
/// export bound to `from` in ECMAScript module output, or a CommonJS emit that renames `require` or `define` or keeps
/// only the first of several `export =`.
pub(super) fn refusal(parsed: &ParsedFile, semantic: &Semantic, transpile: &Transpile) -> Option<&'static str> {
    if transpile.legacy_decorators && has_decorator(parsed) {
        return Some("a decorator under compiler settings whose output the engine does not follow");
    }
    if transpile.lowered && has_call_in_decorator(parsed) {
        return Some("a decorator that loads a module, which the compiler moves behind its class");
    }
    if redeclares_import(parsed, semantic) {
        return Some("an import binding declared again, which the compiler emits around");
    }
    if !transpile.cjs && (parsed.program.body.iter().any(names_from) || attributes_after_template(parsed)) {
        return Some("an import or export the fallback JavaScript reader misreads");
    }
    if !transpile.cjs && esm_assignment_in_using(parsed) {
        return Some("an `export =` beside a `using` declaration, which the compiler rewrites");
    }
    (transpile.cjs && cjs_rewrites(parsed, semantic))
        .then_some("a CommonJS emit that renames require or define, or several `export =`")
}

/// Whether a top-level value import binding shares its name with another declaration: a compiler error after which the
/// emit no longer follows the usual elision.
fn redeclares_import(parsed: &ParsedFile, semantic: &Semantic) -> bool {
    let redeclared = |symbol: Option<oxc_syntax::symbol::SymbolId>| {
        symbol.is_some_and(|symbol| !semantic.scoping().symbol_redeclarations(symbol).is_empty())
    };
    parsed.program.body.iter().any(|statement| match statement {
        Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
            import.specifiers.iter().flatten().any(|specifier| {
                let typed = matches!(specifier, ImportSpecifier(named) if named.import_kind.is_type());
                !typed && redeclared(specifier.local().symbol_id.get())
            })
        }
        Statement::TSImportEqualsDeclaration(equals) if !equals.import_kind.is_type() => {
            redeclared(equals.id.symbol_id.get())
        }
        Statement::ExportDeclaration(export) => match &export.declaration {
            Declaration::TSImportEqualsDeclaration(equals) if !equals.import_kind.is_type() => {
                redeclared(equals.id.symbol_id.get())
            }
            _ => false,
        },
        _ => false,
    })
}

/// Words the fallback JavaScript reader of dependency-cruiser does not take as the alias of `export * as`.
const LOOSE_ALIASES: [&str; 32] = [
    "async",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "finally",
    "for",
    "function",
    "if",
    "in",
    "instanceof",
    "new",
    "return",
    "switch",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "enum",
    "super",
];

/// Whether an import or export statement is one the fallback parser of dependency-cruiser misreads when its strict
/// JavaScript reader fails on newer syntax: a binding named `from`, a string module export name, or `export * as`
/// with a keyword alias. It reads such a statement as ending early.
fn names_from(statement: &Statement) -> bool {
    let misread = |name: &ModuleExportName| name.name() == "from" || matches!(name, ModuleExportName::StringLiteral(_));
    match statement {
        Statement::ImportDeclaration(import) => import.specifiers.iter().flatten().any(|specifier| {
            specifier.local().name == "from" || matches!(specifier, ImportSpecifier(it) if misread(&it.imported))
        }),
        Statement::ExportFromDeclaration(export) => export
            .specifiers
            .iter()
            .any(|it| misread(&it.local) || misread(&it.exported)),
        Statement::ExportNamedDeclaration(export) => export
            .specifiers
            .iter()
            .any(|it| misread(&it.local) || misread(&it.exported)),
        Statement::ExportAllDeclaration(export) => export
            .exported
            .as_ref()
            .is_some_and(|alias| LOOSE_ALIASES.contains(&alias.name().as_str()) || misread(alias)),
        _ => false,
    }
}

/// Whether an import or export with attributes follows a template literal with substitutions, after which the
/// fallback parser can misread the statement.
fn attributes_after_template(parsed: &ParsedFile) -> bool {
    let mut templates = FirstTemplate { start: None };
    templates.visit_program(parsed.program);
    let Some(template) = templates.start else { return false };
    parsed.program.body.iter().any(|statement| {
        let attributed = match statement {
            Statement::ImportDeclaration(import) => import.with_clause.is_some(),
            Statement::ExportFromDeclaration(export) => export.with_clause.is_some(),
            Statement::ExportAllDeclaration(export) => export.with_clause.is_some(),
            _ => false,
        };
        attributed && statement.span().start > template
    })
}

struct FirstTemplate {
    start: Option<u32>,
}

impl<'a> Visit<'a> for FirstTemplate {
    fn visit_template_literal(&mut self, it: &TemplateLiteral<'a>) {
        if !it.expressions.is_empty() {
            self.start = Some(self.start.map_or(it.span.start, |start| start.min(it.span.start)));
        }
        walk::walk_template_literal(self, it);
    }
}

/// Whether ECMAScript module output has an `export =` and a top-level `using` declaration, which moves it into a
/// `try` block the compiler writes as an assignment.
fn esm_assignment_in_using(parsed: &ParsedFile) -> bool {
    let body = &parsed.program.body;
    let using = |statement: &Statement| {
        matches!(
            statement,
            Statement::VariableDeclaration(declaration) if declaration.kind.is_using()
        )
    };
    body.iter()
        .any(|statement| matches!(statement, Statement::TSExportAssignment(_)))
        && body.iter().any(using)
}

/// Whether the CommonJS emit rewrites what the JavaScript reader looks for: a top-level `require` or `define` that is
/// imported or declared in an `export`, whose calls the compiler turns into property reads, or more than one
/// `export =`, of which it writes only the first. Calls of a plain local binding stay as they are written.
fn cjs_rewrites(parsed: &ParsedFile, semantic: &Semantic) -> bool {
    let scoping = semantic.scoping();
    let body = &parsed.program.body;
    let assignment = |statement: &&Statement| matches!(statement, Statement::TSExportAssignment(_));
    let exported = |name: Span| {
        body.iter()
            .any(|it| matches!(it, Statement::ExportDeclaration(export) if export.span.contains_inclusive(name)))
    };
    let rewritten = |name: &str| {
        scoping
            .get_binding(scoping.root_scope_id(), name.into())
            .is_some_and(|symbol| {
                scoping.symbol_flags(symbol).is_import()
                    || !scoping.symbol_redeclarations(symbol).is_empty()
                    || exported(scoping.symbol_span(symbol))
            })
    };
    body.iter().filter(assignment).count() > 1 || ["require", "define"].into_iter().any(rewritten)
}

#[cfg(test)]
mod tests;
