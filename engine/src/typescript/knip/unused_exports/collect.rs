//! What knip reads from one project file for its export checks: `getImportsAndExports`
//! (`typescript/get-imports-and-exports.ts`) with the export, import and member visitors of `typescript/visitors/`.
//! The file's exports with their position, type and JSDoc tags, the exports that alias another (`duplicates`), and
//! what it imports from each project file in knip's import maps. A construct whose handling is not ported here, such as
//! a TypeScript namespace, CommonJS exports or a namespace import used as a plain value, hands the workspace back
//! to knip.
use super::imports::{Named, Names, Package, Phase, Site, identifier_of};
use super::refs::{Finder, Pending, RefCollector};
use crate::typescript::resolve::{Modules, Resolution, is_builtin, with_side_parsed};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, BindingPattern, Class, ClassType, ComputedMemberExpression, Declaration,
    ExportAllDeclaration, ExportDeclaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind,
    ExportFromDeclaration, ExportNamedDeclaration, Expression, ExpressionStatement, ForInStatement, ForOfStatement,
    Function, FunctionType, ImportDeclaration, ImportDeclarationSpecifier, ImportExpression, JSXElement, JSXFragment,
    JSXMemberExpression, JSXMemberExpressionObject, ModuleExportName, ObjectPropertyKind, Program, PropertyKey,
    Statement, StaticMemberExpression, TSEnumDeclaration, TSEnumMemberName, TSExportAssignment,
    TSExternalModuleDeclaration, TSGlobalDeclaration, TSImportEqualsDeclaration, TSImportType, TSNamespaceDeclaration,
    TSNamespaceExportDeclaration, TSQualifiedName, TSTypeName, TSTypeQuery, TSTypeQueryExprName, TSTypeReference,
    TaggedTemplateExpression, VariableDeclaration, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use oxc_span::GetSpan;
use oxc_syntax::scope::ScopeFlags;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// knip's `IMPORT_STAR`, `OPAQUE`, `SIDE_EFFECTS` and `LOADER_DEFAULT` (`constants.ts`).
pub(super) const STAR: &str = "*";
pub(super) const OPAQUE: &str = "__opaque";
pub(super) const SIDE_EFFECTS: &str = "__side-effects";
pub(super) const LOADER: &str = "__loader-default";
const DEFAULT: &str = "default";
const ALIAS_TAG: &str = "@alias";
const TEMPLATE_REQUIRE: &str = "a template literal in require()";

pub(super) type Files = BTreeSet<PathBuf>;
type ByName = BTreeMap<String, Files>;
type ByNameAndAlias = BTreeMap<String, ByName>;

/// knip's `ImportMaps` (`types/module-graph.ts`): what one or more files import from a file, each name with the
/// files that import it.
#[derive(Default, Clone, Debug)]
pub(super) struct Maps {
    pub refs: BTreeSet<String>,
    pub enumerated: BTreeSet<String>,
    pub import: ByName,
    pub import_as: ByNameAndAlias,
    pub import_ns: ByName,
    pub re_export: ByName,
    pub re_export_as: ByNameAndAlias,
    pub re_export_ns: ByName,
}

impl Maps {
    /// `updateImportMaps` of `util/module-graph.ts`.
    pub(super) fn merge(&mut self, other: &Maps) {
        self.refs.extend(other.refs.iter().cloned());
        self.enumerated.extend(other.enumerated.iter().cloned());
        for (into, from) in [
            (&mut self.import, &other.import),
            (&mut self.import_ns, &other.import_ns),
            (&mut self.re_export, &other.re_export),
            (&mut self.re_export_ns, &other.re_export_ns),
        ] {
            merge_names(into, from);
        }
        for (into, from) in [(&mut self.import_as, &other.import_as), (&mut self.re_export_as, &other.re_export_as)] {
            for (name, aliases) in from {
                merge_names(into.entry(name.clone()).or_default(), aliases);
            }
        }
    }
}

fn merge_names(into: &mut ByName, from: &ByName) {
    for (name, files) in from {
        into.entry(name.clone()).or_default().extend(files.iter().cloned());
    }
}

fn add(map: &mut ByName, name: &str, file: &Path) {
    map.entry(name.to_string()).or_default().insert(file.to_path_buf());
}

fn add_alias(map: &mut ByNameAndAlias, name: &str, alias: &str, file: &Path) {
    add(map.entry(name.to_string()).or_default(), alias, file);
}

/// knip's `SYMBOL_TYPE` values that the export checks tell apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Unknown,
    Function,
    Class,
    Type,
    Interface,
    Enum,
    Variable,
}

impl Kind {
    /// The types `analyze` reports as `types` rather than `exports`.
    pub(super) fn is_type(self) -> bool {
        matches!(self, Kind::Enum | Kind::Type | Kind::Interface)
    }
}

/// A name at a place in the file, as knip reports it: `pos` in UTF-16 code units, `line` and `col` from 1.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Spot {
    pub name: String,
    pub pos: usize,
    pub line: usize,
    pub col: usize,
}

/// A member of an exported enum, as `extractEnumMembers` reads it.
#[derive(Debug)]
pub(super) struct Member {
    pub spot: Spot,
    pub tags: BTreeSet<String>,
    pub refs_in_file: bool,
}

/// knip's `Export`, with what the export checks read of it.
#[derive(Debug)]
pub(super) struct Export {
    pub kind: Kind,
    pub spot: Spot,
    pub tags: BTreeSet<String>,
    pub re_export: bool,
    pub members: Vec<Member>,
    pub refs_in_file: bool,
    pub referenced_in: BTreeSet<String>,
}

/// What `getImportsAndExports` answers for a project file, for the export checks.
#[derive(Default, Debug)]
pub(super) struct Facts {
    pub exports: Vec<Export>,
    pub duplicates: Vec<Vec<Spot>>,
    pub internal: BTreeMap<PathBuf, Maps>,
    pub packages: Vec<Package>,
    pub unclassified: Vec<String>,
    pub names: Names,
}

impl Facts {
    pub(super) fn export(&self, name: &str) -> Option<&Export> {
        self.exports.iter().find(|item| item.spot.name == name)
    }
}

/// Byte offsets to knip's UTF-16 positions, lines and columns (`buildLineStarts`, `getLineAndCol`).
struct Lines {
    starts: Vec<usize>,
    units: Vec<usize>,
}

impl Lines {
    fn new(text: &str) -> Lines {
        let mut starts = vec![0];
        let mut units = vec![0];
        let mut count = 0;
        for (at, character) in text.char_indices() {
            count += character.len_utf16();
            if character == '\n' {
                starts.push(at + 1);
                units.push(count);
            }
        }
        Lines { starts, units }
    }

    fn spot(&self, text: &str, name: &str, byte: u32) -> Spot {
        let byte = byte as usize;
        let line = self.starts.partition_point(|start| *start <= byte).max(1) - 1;
        let column = text.get(self.starts[line]..byte).map_or(0, |part| part.encode_utf16().count());
        Spot { name: name.to_string(), pos: self.units[line] + column, line: line + 1, col: column + 1 }
    }
}

/// `buildJSDocTagLookup` of `typescript/visitors/jsdoc.ts`: the `@tags` of each block comment, by where the node it
/// documents starts (past whitespace and line comments).
struct Tags(Vec<(usize, BTreeSet<String>)>);

impl Tags {
    fn new(program: &Program, text: &str) -> Tags {
        let bytes = text.as_bytes();
        let mut entries = Vec::new();
        for comment in program.comments.iter().filter(|comment| comment.is_block()) {
            let (start, end) = (comment.span.start as usize, comment.span.end as usize);
            let value = text.get(start + 2..end.saturating_sub(2)).unwrap_or_default();
            let tags = tags_of(value);
            if tags.is_empty() {
                continue;
            }
            let mut reach = end;
            loop {
                while reach < bytes.len() && matches!(bytes[reach], b' ' | b'\t' | b'\n' | b'\r') {
                    reach += 1;
                }
                if bytes.get(reach..reach + 2) != Some(b"//") {
                    break;
                }
                reach = text[reach + 2..].find('\n').map_or(bytes.len(), |line| reach + 2 + line + 1);
            }
            entries.push((reach, tags));
        }
        Tags(entries)
    }

    fn at(&self, start: u32) -> BTreeSet<String> {
        self.0.iter().find(|(reach, _)| *reach == start as usize).map(|(_, tags)| tags.clone()).unwrap_or_default()
    }
}

fn tags_of(value: &str) -> BTreeSet<String> {
    let bytes = value.as_bytes();
    let mut tags = BTreeSet::new();
    let mut index = 0;
    while let Some(found) = value[index..].find('@') {
        let start = index + found;
        let mut end = start + 1;
        while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
            end += 1;
        }
        if end > start + 1 {
            tags.insert(value[start..end].to_string());
        }
        index = end;
    }
    tags
}

/// The import of a local binding in `localImportMap`: the imported name and the project file it names.
struct Local {
    imported: String,
    target: PathBuf,
    namespace: bool,
}

/// The local declarations knip follows from a call (`localDeclarations`), by kind and span.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum DeclKind {
    Function,
    Class,
    Variable,
}

/// The import modifiers `addImport` tells apart here.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Plain,
    ReExport,
    Opaque,
    Loader,
}

/// The facts of `file`, or why the workspace goes back to knip.
pub(super) fn facts(file: &Path, skip_exports: bool, modules: &Modules) -> Result<Facts, String> {
    let path = file.to_string_lossy();
    let text = std::fs::read_to_string(file).map_err(|_| format!("unread {path}"))?;
    if text.contains("customElement") || text.contains("CustomElementRegistry") {
        return Err(format!("custom elements in {path}"));
    }
    let answer = with_side_parsed(&path, &text, |parsed| {
        let mut collector = Collector::new(file, parsed.text, modules, skip_exports, parsed.program);
        collector.static_imports(parsed.program);
        collector.visit_program(parsed.program);
        collector.follow_calls(parsed.program);
        collector.finish()
    });
    answer.unwrap_or_else(|| Err(format!("not parsed {path}")))
}

struct Collector<'s> {
    file: &'s Path,
    text: &'s str,
    js: bool,
    dts: bool,
    modules: &'s Modules,
    skip_exports: bool,
    lines: Lines,
    tags: Tags,
    locals: HashMap<String, Local>,
    facts: Facts,
    aliased: Vec<(String, Vec<Spot>)>,
    specifier_names: HashSet<String>,
    declared: HashMap<String, Kind>,
    decls: HashMap<String, (DeclKind, u32, u32)>,
    depth: usize,
    destructured: HashSet<String>,
    bare: HashSet<String>,
    referenced_in: HashMap<String, BTreeSet<String>>,
    pending: Vec<Pending>,
    seen: Vec<HashSet<String>>,
    handled_imports: HashSet<u32>,
    uses: HashMap<String, usize>,
    consumed: HashMap<String, usize>,
    bindings: HashMap<String, usize>,
    package_locals: HashSet<String>,
    exportable: HashMap<String, (String, Site)>,
    member_refs: HashSet<(String, String)>,
    trouble: Option<String>,
}

impl<'s> Collector<'s> {
    fn new(file: &'s Path, text: &'s str, modules: &'s Modules, skip_exports: bool, program: &Program) -> Self {
        let name = file.to_string_lossy();
        let js = [".js", ".mjs", ".cjs", ".jsx"].iter().any(|ending| name.ends_with(ending));
        Collector {
            file,
            text,
            js,
            dts: [".d.ts", ".d.cts", ".d.mts"].iter().any(|ending| name.ends_with(ending)),
            modules,
            skip_exports,
            lines: Lines::new(text),
            tags: Tags::new(program, text),
            locals: HashMap::new(),
            facts: Facts { names: Names::new(program, text), ..Facts::default() },
            aliased: Vec::new(),
            specifier_names: HashSet::new(),
            declared: HashMap::new(),
            decls: HashMap::new(),
            depth: 0,
            destructured: HashSet::new(),
            bare: HashSet::new(),
            referenced_in: HashMap::new(),
            pending: Vec::new(),
            seen: Vec::new(),
            handled_imports: HashSet::new(),
            uses: HashMap::new(),
            consumed: HashMap::new(),
            bindings: HashMap::new(),
            package_locals: HashSet::new(),
            exportable: HashMap::new(),
            member_refs: HashSet::new(),
            trouble: None,
        }
    }

    fn unsure(&mut self, reason: &str) {
        if self.trouble.is_none() {
            self.trouble = Some(format!("{reason} in {}", self.file.display()));
        }
    }

    fn hand_back(&mut self, reason: &str) {
        if !self.facts.unclassified.iter().any(|name| name == reason) {
            self.facts.unclassified.push(reason.to_string());
        }
    }

    fn name(&mut self, specifier: &str, site: Site) {
        let spot = self.lines.spot(self.text, "", site.at);
        let type_only = self.dts || site.type_only;
        let (pos, line, col, phase) = (spot.pos, spot.line, spot.col, site.phase);
        self.facts.names.named.push(Named { specifier: specifier.to_string(), pos, line, col, type_only, phase });
    }

    /// `export { a }` of an imported name: the parser lists it with the module of the import, so knip's
    /// `staticExports` loop imports that module once more, where the import names it and as type-only as the import.
    fn name_exported_imports(&mut self, export: &ExportNamedDeclaration) {
        for specifier in &export.specifiers {
            let found = identifier_name(&specifier.local).and_then(|local| self.exportable.get(&local).cloned());
            if let Some((module, site)) = found {
                self.name(&module, site);
            }
        }
    }

    fn target(&self, specifier: &str) -> Option<PathBuf> {
        self.modules.followed(specifier, self.file)
    }

    /// `addImport` and `addInternalImport` for an import of a project file: the name lands in the import maps of the
    /// file it names. Packages and names that resolve to nothing are listed as they are written, for the dependency
    /// checks.
    fn add_import(
        &mut self,
        specifier: &str,
        identifier: Option<&str>,
        alias: Option<&str>,
        namespace: Option<&str>,
        how: How,
        site: Site,
    ) {
        if specifier.is_empty() {
            return;
        }
        if !is_builtin(specifier) {
            self.name(specifier, site);
        }
        let target = match self.modules.classify(specifier, self.file) {
            Resolution::Builtin => return,
            Resolution::Project(target) => target,
            Resolution::Package(found) => {
                let _ = found;
                return self.package(specifier, identifier, site, true);
            }
            Resolution::Missing => return self.package(specifier, identifier, site, false),
            Resolution::Unsure => return self.facts.unclassified.push(specifier.to_string()),
        };
        let identifier = identifier.unwrap_or(match how {
            How::Opaque => OPAQUE,
            How::Loader => LOADER,
            _ => SIDE_EFFECTS,
        });
        let file = self.file;
        let maps = self.facts.internal.entry(target).or_default();
        let star = identifier == STAR;
        if how == How::ReExport {
            match (star, namespace, alias) {
                (true, Some(namespace), _) => add(&mut maps.re_export_ns, namespace, file),
                (_, _, Some(alias)) => add_alias(&mut maps.re_export_as, identifier, alias, file),
                _ => add(&mut maps.re_export, identifier, file),
            }
            return;
        }
        match alias.filter(|alias| *alias != identifier) {
            Some(alias) if star => add(&mut maps.import_ns, alias, file),
            Some(alias) => add_alias(&mut maps.import_as, identifier, alias, file),
            None if !star => add(&mut maps.import, identifier, file),
            None => {}
        }
    }

    fn package(&mut self, specifier: &str, identifier: Option<&str>, site: Site, resolved: bool) {
        if !resolved && specifier.starts_with("virtual:") {
            return;
        }
        let spot = self.lines.spot(self.text, "", site.at);
        self.facts.packages.push(Package {
            specifier: specifier.to_string(),
            identifier: identifier_of(identifier),
            pos: spot.pos,
            line: spot.line,
            col: spot.col,
            type_only: self.dts || site.type_only,
            resolved,
            phase: site.phase,
        });
    }

    fn maps_of_local(&mut self, name: &str) -> Option<&mut Maps> {
        let target = self.locals.get(name)?.target.clone();
        Some(self.facts.internal.entry(target).or_default())
    }

    fn is_namespace(&self, name: &str) -> bool {
        self.locals.get(name).is_some_and(|local| local.namespace)
    }

    /// A use of a namespace import that knip's visitors read; any other use makes the file `Unsure`.
    fn consume(&mut self, name: &str) {
        if self.is_namespace(name) {
            *self.consumed.entry(name.to_string()).or_default() += 1;
        }
    }

    fn add_ref(&mut self, local: &str, reference: String) {
        if let Some(maps) = self.maps_of_local(local) {
            maps.refs.insert(reference);
        }
    }

    fn add_enumerated(&mut self, local: &str) {
        if let Some(maps) = self.maps_of_local(local) {
            maps.enumerated.insert(local.to_string());
        }
    }

    fn add_opaque(&mut self, local: &str) {
        let file = self.file;
        if let Some(maps) = self.maps_of_local(local) {
            add(&mut maps.import, OPAQUE, file);
        }
    }

    /// The loop over `staticImports` in `getImportsAndExports`.
    fn static_imports(&mut self, program: &Program) {
        for statement in &program.body {
            if let Statement::ImportDeclaration(import) = statement {
                self.static_import(import);
            }
        }
    }

    fn static_import(&mut self, import: &ImportDeclaration) {
        if import.phase.is_some() {
            return self.unsure("an import with a phase");
        }
        let Some(specifier) = import.source.value.as_str() else { return self.unsure("a module name") };
        let specifiers = import.specifiers.as_ref().filter(|list| !list.is_empty());
        let Some(specifiers) = specifiers else {
            let site = Site::new(import.source.span.start, false, Phase::Import);
            return self.add_import(specifier, None, None, None, How::Plain, site);
        };
        let target = self.target(specifier);
        let of_package =
            matches!(self.modules.classify(specifier, self.file), Resolution::Package(_) | Resolution::Missing);
        for entry in specifiers {
            let (imported, local) = match entry {
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(it) => (STAR.to_string(), it.local.name),
                ImportDeclarationSpecifier::ImportDefaultSpecifier(it) => (DEFAULT.to_string(), it.local.name),
                ImportDeclarationSpecifier::ImportSpecifier(it) => (export_name(&it.imported), it.local.name),
            };
            let local = local.to_string();
            *self.bindings.entry(local.clone()).or_default() += 1;
            let alias = (local != imported).then_some(local.as_str());
            let type_only = import.import_kind.is_type()
                || matches!(entry, ImportDeclarationSpecifier::ImportSpecifier(it) if it.import_kind.is_type());
            let site = Site::new(import.source.span.start, type_only, Phase::Import);
            self.add_import(specifier, Some(&imported), alias, None, How::Plain, site);
            if imported != STAR && !is_builtin(specifier) {
                let exported = Site::new(site.at, type_only, Phase::Export);
                self.exportable.insert(local.clone(), (specifier.to_string(), exported));
            }
            if of_package {
                self.package_locals.insert(local.clone());
            }
            if let Some(target) = &target {
                let namespace = imported == STAR;
                self.locals.insert(local.clone(), Local { imported, target: target.clone(), namespace });
            }
        }
    }

    /// `addExport` of `walk.ts`: a second export of a name merges its tags and keeps the last `isReExport`.
    fn add_export(
        &mut self,
        name: &str,
        kind: Kind,
        at: u32,
        re_export: bool,
        tags: BTreeSet<String>,
        members: Vec<Member>,
    ) {
        if let Some(item) = self.facts.exports.iter_mut().find(|item| item.spot.name == name) {
            item.tags.extend(tags);
            item.re_export = re_export;
            item.members.extend(members);
            return;
        }
        let spot = self.lines.spot(self.text, name, at);
        let item = Export { kind, spot, tags, re_export, members, refs_in_file: false, referenced_in: BTreeSet::new() };
        self.facts.exports.push(item);
    }

    /// `collectRefsInType` for the export `name`: the local names its type or signature refers to.
    fn collect(&mut self, export: &str, signature_only: bool, run: impl FnOnce(&mut RefCollector)) {
        self.seen.push(HashSet::new());
        let seen = self.seen.len() - 1;
        let mut collector = RefCollector::new(export, signature_only, seen, &mut self.referenced_in, &mut self.pending);
        run(&mut collector);
    }

    fn add_ref_in_export(&mut self, name: &str, export: &str) {
        self.referenced_in.entry(name.to_string()).or_default().insert(export.to_string());
    }

    /// Re-exports of an imported local (`export { x }`, `export const y = x`, `export default x`) in the import maps.
    fn re_export_local(&mut self, local: &str, exported: &str) -> bool {
        let Some(found) = self.locals.get(local) else { return false };
        let (namespace, imported) = (found.namespace, found.imported.clone());
        let file = self.file;
        if let Some(maps) = self.maps_of_local(local) {
            match (namespace, imported == exported) {
                (true, _) => add(&mut maps.re_export_ns, exported, file),
                (false, false) => add_alias(&mut maps.re_export_as, &imported, exported, file),
                (false, true) => add(&mut maps.re_export, &imported, file),
            }
        }
        self.consume(local);
        true
    }

    fn alias_export(&mut self, original: &str, alias: &str, at: u32) {
        let Some(existing) = self.facts.export(original).map(|item| item.spot.clone()) else { return };
        let spot = self.lines.spot(self.text, alias, at);
        match self.aliased.iter_mut().find(|(name, _)| name == original) {
            Some((_, spots)) => spots.push(spot),
            None => self.aliased.push((original.to_string(), vec![existing, spot])),
        }
    }

    /// `handleExportNamed` for an exported declaration.
    fn export_declaration(&mut self, export: &ExportDeclaration) {
        let tags = self.tags.at(export.span.start);
        match &export.declaration {
            Declaration::VariableDeclaration(declaration) => {
                for declarator in &declaration.declarations {
                    self.export_declarator(declarator, &tags);
                }
            }
            Declaration::FunctionDeclaration(function) => {
                let Some(id) = &function.id else { return };
                let name = id.name.to_string();
                self.add_export(&name, Kind::Function, id.span.start, false, tags, Vec::new());
                let signature_only = function.return_type.is_some();
                let flags = ScopeFlags::Function;
                self.collect(&name, signature_only, |collector| collector.visit_function(function, flags));
            }
            Declaration::ClassDeclaration(class) => {
                let Some(id) = &class.id else { return };
                let name = id.name.to_string();
                self.add_export(&name, Kind::Class, id.span.start, false, tags, Vec::new());
                self.collect(&name, true, |collector| collector.visit_class(class));
            }
            Declaration::TSTypeAliasDeclaration(alias) => {
                let name = alias.id.name.to_string();
                self.add_export(&name, Kind::Type, alias.id.span.start, false, tags, Vec::new());
                self.collect(&name, false, |collector| collector.visit_ts_type(&alias.type_annotation));
            }
            Declaration::TSInterfaceDeclaration(interface) => {
                let name = interface.id.name.to_string();
                self.add_export(&name, Kind::Interface, interface.id.span.start, false, tags, Vec::new());
                self.collect(&name, false, |collector| collector.visit_ts_interface_body(&interface.body));
                for heritage in &interface.extends {
                    if let TSTypeName::IdentifierReference(base) = &heritage.type_name {
                        self.add_ref_in_export(base.name.as_str(), &name);
                    }
                }
            }
            Declaration::TSEnumDeclaration(declaration) => {
                let name = declaration.id.name.to_string();
                let members = self.enum_members(declaration);
                self.add_export(&name, Kind::Enum, declaration.id.span.start, false, tags, members);
            }
            _ => self.unsure("an exported namespace or import alias"),
        }
    }

    /// `extractEnumMembers`: each member with the place and tags of its name; `hasRefsInFile` starts false.
    fn enum_members(&mut self, declaration: &TSEnumDeclaration) -> Vec<Member> {
        let mut found = Vec::new();
        for member in &declaration.body.members {
            let written = self.text.get(member.id.span().start as usize..member.id.span().end as usize);
            if written.is_some_and(|written| written.contains('\\')) {
                self.unsure("an escape in an enum member name");
            }
            let name = match &member.id {
                TSEnumMemberName::Identifier(id) => id.name.to_string(),
                TSEnumMemberName::String(text) => text.value.as_str().map(String::from).unwrap_or_default(),
                _ => String::new(),
            };
            let spot = self.lines.spot(self.text, &name, member.id.span().start);
            found.push(Member { spot, tags: self.tags.at(member.span.start), refs_in_file: name.is_empty() });
        }
        found
    }

    fn export_declarator(&mut self, declarator: &VariableDeclarator, tags: &BTreeSet<String>) {
        let names: Vec<(String, u32)> = match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                return self.export_identifier(declarator, id.name.as_str(), id.span.start, tags);
            }
            BindingPattern::ObjectPattern(pattern) => {
                let values = pattern.properties.iter().map(|property| match &property.value {
                    BindingPattern::AssignmentPattern(assigned) => &assigned.left,
                    other => other,
                });
                let mut found: Vec<(String, u32)> = values.filter_map(bound).collect();
                found.extend(pattern.rest.iter().filter_map(|rest| bound(&rest.argument)));
                found
            }
            BindingPattern::ArrayPattern(pattern) => {
                let mut found: Vec<(String, u32)> = pattern.elements.iter().flatten().filter_map(bound).collect();
                found.extend(pattern.rest.iter().filter_map(|rest| bound(&rest.argument)));
                found
            }
            BindingPattern::AssignmentPattern(_) => Vec::new(),
        };
        for (name, at) in names {
            self.add_export(&name, Kind::Unknown, at, false, tags.clone(), Vec::new());
            if let Some(init) = &declarator.init {
                self.collect(&name, false, |collector| collector.visit_expression(init));
            }
            self.destructured.insert(name);
        }
    }

    fn export_identifier(&mut self, declarator: &VariableDeclarator, name: &str, at: u32, tags: &BTreeSet<String>) {
        let mut re_export = false;
        if let Some(Expression::Identifier(init)) = &declarator.init {
            re_export = self.re_export_local(init.name.as_str(), name);
        }
        if let Some(Expression::ObjectExpression(object)) = &declarator.init
            && spreads_import(object, &self.locals)
        {
            self.unsure("an export that spreads an import");
        }
        self.add_export(name, Kind::Unknown, at, re_export, tags.clone(), Vec::new());
        match (&declarator.type_annotation, &declarator.init) {
            (Some(annotation), _) => {
                self.collect(name, true, |collector| collector.visit_ts_type_annotation(annotation));
            }
            (None, Some(init)) => {
                let signature_only = has_return_type(init);
                self.collect(name, signature_only, |collector| collector.visit_expression(init));
            }
            (None, None) => {}
        }
        if let Some(Expression::Identifier(init)) = &declarator.init
            && !tags.contains(ALIAS_TAG)
            && self.facts.export(init.name.as_str()).is_some_and(|existing| !existing.re_export)
        {
            self.alias_export(init.name.as_str(), name, at);
        }
    }

    /// `handleExportNamed` for `export { a, b as c }` without a source.
    fn export_specifiers(&mut self, export: &ExportNamedDeclaration) {
        let tags = self.tags.at(export.span.start);
        for specifier in &export.specifiers {
            let local = identifier_name(&specifier.local);
            let Some(exported) = identifier_name(&specifier.exported).or_else(|| local.clone()) else { continue };
            let type_only = export.export_kind.is_type() || specifier.export_kind.is_type();
            if local.as_ref().is_some_and(|local| self.package_locals.contains(local)) {
                self.facts.unclassified.push("an export of an imported package binding".to_string());
            }
            let re_export = local.as_ref().is_some_and(|local| self.re_export_local(local, &exported));
            let kind = if type_only { Kind::Type } else { Kind::Unknown };
            self.add_export(&exported, kind, specifier.exported.span().start, re_export, tags.clone(), Vec::new());
            self.specifier_names.insert(exported);
        }
    }

    /// The `staticExports` loop and `handleExportNamed` for `export { a } from './b'`.
    fn export_from(&mut self, export: &ExportFromDeclaration) {
        let Some(specifier) = export.source.value.as_str() else { return self.unsure("a module name") };
        for item in &export.specifiers {
            let imported = export_name(&item.local);
            let exported = export_name(&item.exported);
            let alias = (exported != imported).then_some(exported.as_str());
            let site = Site::new(
                export.source.span.start,
                export.export_kind.is_type() || item.export_kind.is_type(),
                Phase::Export,
            );
            self.add_import(specifier, Some(&imported), alias, None, How::ReExport, site);
        }
        if self.skip_exports {
            return;
        }
        let tags = self.tags.at(export.span.start);
        for item in &export.specifiers {
            let exported = identifier_name(&item.exported).or_else(|| identifier_name(&item.local));
            let Some(exported) = exported else { continue };
            let type_only = export.export_kind.is_type() || item.export_kind.is_type();
            let mut all = tags.clone();
            all.extend(self.tags.at(item.span.start));
            let kind = if type_only { Kind::Type } else { Kind::Unknown };
            self.add_export(&exported, kind, item.exported.span().start, true, all, Vec::new());
        }
    }

    /// `handleExportDefault`.
    fn export_default(&mut self, export: &ExportDefaultDeclaration) {
        let tags = self.tags.at(export.span.start);
        let (kind, at) = match &export.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                let signature_only = function.return_type.is_some();
                let flags = ScopeFlags::Function;
                self.collect(DEFAULT, signature_only, |collector| collector.visit_function(function, flags));
                (Kind::Function, function.id.as_ref().map_or(function.span.start, |id| id.span.start))
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                self.collect(DEFAULT, true, |collector| collector.visit_class(class));
                (Kind::Class, class.id.as_ref().map_or(class.span.start, |id| id.span.start))
            }
            ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => {
                self.collect(DEFAULT, false, |collector| collector.visit_ts_interface_body(&interface.body));
                (Kind::Interface, interface.id.span.start)
            }
            ExportDefaultDeclarationKind::Identifier(identifier) => {
                let name = identifier.name.to_string();
                let kind = self.declared.get(&name).copied().unwrap_or(Kind::Unknown);
                self.re_export_local(&name, DEFAULT);
                let original = self.facts.export(&name).is_some();
                if !tags.contains(ALIAS_TAG) && !self.specifier_names.contains(&name) && original {
                    self.alias_export(&name, DEFAULT, identifier.span.start);
                }
                (kind, identifier.span.start)
            }
            other => (Kind::Unknown, other.span().start),
        };
        self.add_export(DEFAULT, kind, at, false, tags, Vec::new());
    }

    /// The loop of `walkAST` over the calls it collected, run until no more come up.
    fn follow_calls(&mut self, program: &Program) {
        while !self.pending.is_empty() {
            let mut jobs = Finder::default();
            for job in std::mem::take(&mut self.pending) {
                match job {
                    Pending::Call { name, export, seen } => {
                        if self.seen[seen].contains(&name) {
                            continue;
                        }
                        let Some(&(kind, start, end)) = self.decls.get(&name) else { continue };
                        self.seen[seen].insert(name);
                        jobs.add(kind, start, end, export, seen, None);
                    }
                    Pending::Member { object, property, export, seen } => {
                        if self.seen[seen].contains(&format!("{object}.{property}")) {
                            continue;
                        }
                        let Some(&(DeclKind::Variable, start, end)) = self.decls.get(&object) else { continue };
                        jobs.add(DeclKind::Variable, start, end, export, seen, Some((object, property)));
                    }
                }
            }
            jobs.run(program, &mut self.referenced_in, &mut self.pending, &mut self.seen);
        }
    }

    fn finish(mut self) -> Result<Facts, String> {
        let consumed = |name: &String| self.consumed.get(name).copied().unwrap_or(0);
        let mut values = self.uses.iter().filter(|(name, count)| consumed(*name) != **count);
        if let Some((name, _)) = values.next() {
            let reason = format!("namespace import {name} used as a value");
            self.unsure(&reason);
        }
        let shadowed = self.locals.keys().find(|name| self.bindings.get(*name).copied().unwrap_or(0) > 1).cloned();
        if let Some(name) = shadowed {
            self.unsure(&format!("import {name} shadowed"));
        }
        let rebound = self
            .facts
            .exports
            .iter()
            .find(|item| !item.members.is_empty() && self.bindings.get(&item.spot.name).copied().unwrap_or(0) > 1);
        if let Some(name) = rebound.map(|item| item.spot.name.clone()) {
            self.unsure(&format!("enum {name} bound more than once"));
        }
        if let Some(trouble) = self.trouble {
            return Err(trouble);
        }
        for item in &mut self.facts.exports {
            for member in &mut item.members {
                let key = (item.spot.name.clone(), member.spot.name.clone());
                member.refs_in_file |= self.member_refs.contains(&key);
            }
            item.referenced_in = self.referenced_in.get(&item.spot.name).cloned().unwrap_or_default();
            item.refs_in_file = self.bare.contains(&item.spot.name);
        }
        self.facts.packages.sort_by_key(|item| item.phase);
        self.facts.names.named.sort_by_key(|item| item.phase);
        self.facts.duplicates = self.aliased.into_iter().map(|(_, spots)| spots).collect();
        Ok(self.facts)
    }

    fn member(&mut self, object: &Expression, property: Option<&str>, computed: bool) {
        if let Expression::Identifier(root) = object {
            let name = root.name.to_string();
            if !self.locals.contains_key(&name) {
                if let Some(property) = property
                    && !computed
                {
                    self.member_refs.insert((name, property.to_string()));
                }
                return;
            }
            match property {
                Some(property) => self.add_ref(&name, format!("{name}.{property}")),
                None if computed && self.is_namespace(&name) => self.add_opaque(&name),
                None => return,
            }
            self.consume(&name);
            return;
        }
        let Some(property) = property else { return };
        let mut parts = vec![property.to_string()];
        let mut current = object;
        while let Expression::StaticMemberExpression(inner) = current {
            parts.insert(0, inner.property.name.to_string());
            current = &inner.object;
            if parts.len() > 3 {
                return;
            }
        }
        if let Expression::Identifier(root) = current
            && self.locals.contains_key(root.name.as_str())
        {
            let name = root.name.to_string();
            self.add_ref(&name, format!("{name}.{}", parts.join(".")));
        } else if let Expression::Identifier(root) = current
            && !computed
        {
            self.push_member_paths(root.name.as_str(), &parts);
        }
    }

    fn rooted_in_import(&self, expression: &Expression) -> bool {
        match expression {
            Expression::Identifier(root) => self.locals.contains_key(root.name.as_str()),
            Expression::StaticMemberExpression(member) => self.rooted_in_import(&member.object),
            _ => false,
        }
    }

    fn push_member_paths(&mut self, root: &str, parts: &[String]) {
        for end in 1..=parts.len() {
            self.member_refs.insert((root.to_string(), parts[..end].join(".")));
        }
    }

    fn mark_if_namespace(&mut self, expression: &Expression) {
        if let Expression::Identifier(name) = expression
            && self.is_namespace(name.name.as_str())
        {
            let name = name.name.to_string();
            self.add_ref(&name, name.clone());
            self.consume(&name);
        }
    }

    /// `handleCallExpression` for the calls that change the import maps.
    fn call(&mut self, call: &oxc_ast::ast::CallExpression) {
        if let Expression::Identifier(callee) = &call.callee
            && callee.name == "require"
            && let [Argument::TemplateLiteral(_)] = call.arguments.as_slice()
        {
            self.hand_back(TEMPLATE_REQUIRE);
            self.facts.names.gap(TEMPLATE_REQUIRE);
            return;
        }
        if let Expression::Identifier(callee) = &call.callee
            && callee.name == "require"
            && let [Argument::StringLiteral(literal)] = call.arguments.as_slice()
        {
            if let Some(specifier) = literal.value.as_str() {
                let site = Site::new(literal.span.start, false, Phase::Walk);
                self.add_import(specifier, Some(DEFAULT), None, None, How::Plain, site);
            }
            return;
        }
        if let Expression::StaticMemberExpression(member) = &call.callee
            && matches!(&member.object, Expression::Identifier(object) if object.name == "Object")
            && matches!(member.property.name.as_str(), "keys" | "values" | "entries" | "getOwnPropertyNames")
        {
            for argument in &call.arguments {
                let Argument::Identifier(name) = argument else { continue };
                let name = name.name.to_string();
                match self.is_namespace(&name) {
                    true => self.add_opaque(&name),
                    false => {
                        self.add_ref(&name, name.clone());
                        self.add_enumerated(&name);
                    }
                }
                self.consume(&name);
            }
            return;
        }
        for argument in &call.arguments {
            match argument {
                Argument::Identifier(_) => self.mark_if_namespace(argument.to_expression()),
                Argument::ArrowFunctionExpression(arrow) if arrow.is_expression() => self.loader(arrow),
                Argument::ArrayExpression(array) => {
                    for element in &array.elements {
                        if let Some(expression) = element_expression(element) {
                            self.mark_if_namespace(expression);
                        }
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

    /// `() => import('./x')` passed to a call: a loader import of the default export.
    fn loader(&mut self, arrow: &oxc_ast::ast::ArrowFunctionExpression) {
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

    /// The object pattern branch of `handleVariableDeclarator`: `const { a } = Local` and `const { a } = Local.b.c` use
    /// the members `a` of an imported name, and the defaults of the pattern use imported names.
    fn destructure(&mut self, declarator: &VariableDeclarator, init: &Expression) {
        let BindingPattern::ObjectPattern(pattern) = &declarator.id else { return };
        let mut path: Vec<String> = Vec::new();
        let mut current = init;
        while let Expression::StaticMemberExpression(member) = current {
            path.insert(0, member.property.name.to_string());
            current = &member.object;
        }
        if let Expression::Identifier(root) = current
            && let Some(found) = self.locals.get(root.name.as_str())
        {
            let (imported, namespace) = (found.imported.clone(), found.namespace);
            let name = root.name.to_string();
            let first = if namespace { name.clone() } else { imported };
            let prefix = std::iter::once(first).chain(path.iter().cloned()).collect::<Vec<_>>().join(".");
            let plain = path.is_empty();
            for property in &pattern.properties {
                if let PropertyKey::StaticIdentifier(key) = &property.key {
                    self.add_ref(&name, format!("{prefix}.{}", key.name));
                }
            }
            if namespace && plain {
                if pattern.rest.is_some() {
                    self.add_opaque(&name);
                }
                self.consume(&name);
            }
        }
        for property in &pattern.properties {
            let BindingPattern::AssignmentPattern(assigned) = &property.value else { continue };
            let Expression::Identifier(default) = &assigned.right else { continue };
            let name = default.name.to_string();
            if self.locals.contains_key(&name) {
                match self.is_namespace(&name) {
                    true => self.add_opaque(&name),
                    false => self.add_ref(&name, name.clone()),
                }
                self.consume(&name);
            }
        }
    }

    /// `handleVariableDeclarator` for `require` bindings; bindings of `import()` go back to knip.
    fn declarator(&mut self, declarator: &VariableDeclarator) {
        let Some(init) = &declarator.init else { return };
        if let (BindingPattern::BindingIdentifier(_), Expression::Identifier(source)) = (&declarator.id, init)
            && self.locals.contains_key(source.name.as_str())
            && !self.is_namespace(source.name.as_str())
        {
            return self.unsure("an alias of an import");
        }
        let unwrapped = match init {
            Expression::AwaitExpression(waited) => &waited.argument,
            other => other,
        };
        if matches!(unwrapped, Expression::ImportExpression(_)) || is_promise_all(unwrapped) {
            return self.unsure("a binding of import()");
        }
        let Expression::CallExpression(call) = init else { return self.destructure(declarator, init) };
        let (required, argument_at) = match (&call.callee, call.arguments.as_slice()) {
            (Expression::Identifier(callee), [Argument::StringLiteral(literal)]) if callee.name == "require" => {
                (literal.value.as_str(), literal.span.start)
            }
            (Expression::Identifier(callee), [Argument::TemplateLiteral(_)]) if callee.name == "require" => {
                self.hand_back(TEMPLATE_REQUIRE);
                self.facts.names.gap(TEMPLATE_REQUIRE);
                return;
            }
            _ => return self.destructure(declarator, init),
        };
        let Some(specifier) = required else { return };
        let site = Site::new(argument_at, false, Phase::Walk);
        match &declarator.id {
            BindingPattern::BindingIdentifier(id) => {
                self.add_import(specifier, Some(DEFAULT), Some(id.name.as_str()), None, How::Plain, site);
            }
            BindingPattern::ObjectPattern(pattern) => {
                if pattern.rest.is_some() {
                    return self.unsure("a rest binding of require()");
                }
                for property in &pattern.properties {
                    let imported = match &property.key {
                        PropertyKey::StaticIdentifier(key) => Some(key.name.to_string()),
                        PropertyKey::StringLiteral(key) => key.value.as_str().map(String::from),
                        _ => None,
                    };
                    let local = match &property.value {
                        BindingPattern::BindingIdentifier(id) => Some(id.name.to_string()),
                        _ => imported.clone(),
                    };
                    let alias = local.filter(|local| Some(local) != imported.as_ref());
                    let site = Site::new(property.key.span().start, false, Phase::Walk);
                    self.add_import(specifier, imported.as_deref(), alias.as_deref(), None, How::Plain, site);
                }
            }
            _ => self.add_import(specifier, None, None, None, How::Plain, site),
        }
    }
}

impl<'a> Visit<'a> for Collector<'_> {
    fn visit_import_declaration(&mut self, _it: &ImportDeclaration<'a>) {}

    fn visit_export_declaration(&mut self, it: &ExportDeclaration<'a>) {
        if !self.skip_exports {
            self.export_declaration(it);
        }
        walk::walk_export_declaration(self, it);
    }

    fn visit_export_named_declaration(&mut self, it: &ExportNamedDeclaration<'a>) {
        self.name_exported_imports(it);
        if !self.skip_exports {
            self.export_specifiers(it);
        }
        walk::walk_export_named_declaration(self, it);
    }

    fn visit_export_from_declaration(&mut self, it: &ExportFromDeclaration<'a>) {
        self.export_from(it);
    }

    fn visit_export_all_declaration(&mut self, it: &ExportAllDeclaration<'a>) {
        let Some(specifier) = it.source.value.as_str() else { return self.unsure("a module name") };
        let namespace = it.exported.as_ref().map(export_name);
        let site = Site::new(it.source.span.start, it.export_kind.is_type(), Phase::Export);
        self.add_import(specifier, Some(STAR), None, namespace.as_deref(), How::ReExport, site);
    }

    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        if !self.skip_exports {
            self.export_default(it);
        }
        walk::walk_export_default_declaration(self, it);
    }

    fn visit_ts_export_assignment(&mut self, _it: &TSExportAssignment<'a>) {
        self.unsure("export =");
    }

    fn visit_ts_namespace_export_declaration(&mut self, _it: &TSNamespaceExportDeclaration<'a>) {
        self.unsure("export as namespace");
    }

    fn visit_ts_import_equals_declaration(&mut self, _it: &TSImportEqualsDeclaration<'a>) {
        self.unsure("import =");
    }

    fn visit_ts_namespace_declaration(&mut self, _it: &TSNamespaceDeclaration<'a>) {
        self.unsure("a namespace");
    }

    fn visit_ts_external_module_declaration(&mut self, _it: &TSExternalModuleDeclaration<'a>) {
        self.unsure("a module declaration");
    }

    fn visit_ts_global_declaration(&mut self, _it: &TSGlobalDeclaration<'a>) {
        self.unsure("a global declaration");
    }

    fn visit_block_statement(&mut self, it: &oxc_ast::ast::BlockStatement<'a>) {
        self.depth += 1;
        walk::walk_block_statement(self, it);
        self.depth -= 1;
    }

    fn visit_function_body(&mut self, it: &oxc_ast::ast::FunctionBody<'a>) {
        self.depth += 1;
        walk::walk_function_body(self, it);
        self.depth -= 1;
    }

    fn visit_function(&mut self, it: &Function<'a>, flags: ScopeFlags) {
        if it.r#type == FunctionType::FunctionDeclaration
            && let Some(id) = &it.id
        {
            self.declared.insert(id.name.to_string(), Kind::Function);
            self.decls.insert(id.name.to_string(), (DeclKind::Function, it.span.start, it.span.end));
        }
        walk::walk_function(self, it, flags);
    }

    fn visit_class(&mut self, it: &Class<'a>) {
        if it.r#type == ClassType::ClassDeclaration
            && let Some(id) = &it.id
        {
            self.declared.insert(id.name.to_string(), Kind::Class);
            self.decls.insert(id.name.to_string(), (DeclKind::Class, it.span.start, it.span.end));
        }
        walk::walk_class(self, it);
    }

    fn visit_variable_declaration(&mut self, it: &VariableDeclaration<'a>) {
        for declarator in &it.declarations {
            if let BindingPattern::BindingIdentifier(id) = &declarator.id {
                self.declared.insert(id.name.to_string(), Kind::Variable);
                if self.depth == 0 {
                    let span = (declarator.span.start, declarator.span.end);
                    self.decls.insert(id.name.to_string(), (DeclKind::Variable, span.0, span.1));
                }
            }
        }
        walk::walk_variable_declaration(self, it);
    }

    fn visit_ts_enum_declaration(&mut self, it: &TSEnumDeclaration<'a>) {
        self.declared.insert(it.id.name.to_string(), Kind::Enum);
        walk::walk_ts_enum_declaration(self, it);
    }

    fn visit_variable_declarator(&mut self, it: &VariableDeclarator<'a>) {
        self.declarator(it);
        walk::walk_variable_declarator(self, it);
    }

    fn visit_expression_statement(&mut self, it: &ExpressionStatement<'a>) {
        if let Expression::Identifier(name) = &it.expression
            && self.destructured.contains(name.name.as_str())
        {
            self.bare.insert(name.name.to_string());
        }
        if self.js && is_commonjs_export(&it.expression) {
            self.unsure("CommonJS exports");
        }
        walk::walk_expression_statement(self, it);
    }

    fn visit_call_expression(&mut self, it: &oxc_ast::ast::CallExpression<'a>) {
        self.call(it);
        walk::walk_call_expression(self, it);
    }

    fn visit_tagged_template_expression(&mut self, it: &TaggedTemplateExpression<'a>) {
        if matches!(&it.tag, Expression::Identifier(tag) if tag.name == "$") {
            self.facts.names.gap("a shell script in a $ template");
        }
        walk::walk_tagged_template_expression(self, it);
    }

    fn visit_jsx_element(&mut self, it: &JSXElement<'a>) {
        self.facts.names.jsx(self.file);
        walk::walk_jsx_element(self, it);
    }

    fn visit_jsx_fragment(&mut self, it: &JSXFragment<'a>) {
        self.facts.names.jsx(self.file);
        walk::walk_jsx_fragment(self, it);
    }

    fn visit_import_expression(&mut self, it: &ImportExpression<'a>) {
        if !self.handled_imports.contains(&it.span.start)
            && let Some(specifier) = string_value(&it.source)
        {
            let site = Site::new(it.source.span().start, false, Phase::Walk);
            self.add_import(&specifier, None, None, None, How::Opaque, site);
        }
        walk::walk_import_expression(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
        self.member(&it.object, Some(it.property.name.as_str()), false);
        walk::walk_static_member_expression(self, it);
    }

    fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
        let property = string_value(&it.expression);
        if property.is_some() && self.rooted_in_import(&it.object) && !matches!(&it.object, Expression::Identifier(_)) {
            self.unsure("a computed member of an import member");
        }
        self.member(&it.object, property.as_deref(), true);
        walk::walk_computed_member_expression(self, it);
    }

    fn visit_spread_element(&mut self, it: &oxc_ast::ast::SpreadElement<'a>) {
        if let Expression::Identifier(name) = &it.argument
            && self.locals.contains_key(name.name.as_str())
            && !self.is_namespace(name.name.as_str())
        {
            self.unsure("a spread of an import");
        }
        walk::walk_spread_element(self, it);
    }

    fn visit_jsx_member_expression(&mut self, it: &JSXMemberExpression<'a>) {
        if let JSXMemberExpressionObject::IdentifierReference(object) = &it.object
            && self.locals.contains_key(object.name.as_str())
        {
            let name = object.name.to_string();
            self.add_ref(&name, format!("{name}.{}", it.property.name));
            self.consume(&name);
        }
        walk::walk_jsx_member_expression(self, it);
    }

    fn visit_for_in_statement(&mut self, it: &ForInStatement<'a>) {
        self.iterated(&it.right);
        walk::walk_for_in_statement(self, it);
    }

    fn visit_for_of_statement(&mut self, it: &ForOfStatement<'a>) {
        self.iterated(&it.right);
        walk::walk_for_of_statement(self, it);
    }

    fn visit_ts_qualified_name(&mut self, it: &TSQualifiedName<'a>) {
        let mut parts = vec![it.right.name.to_string()];
        let mut left = &it.left;
        while let TSTypeName::QualifiedName(inner) = left {
            parts.insert(0, inner.right.name.to_string());
            left = &inner.left;
        }
        if let TSTypeName::IdentifierReference(root) = left
            && self.locals.contains_key(root.name.as_str())
        {
            let name = root.name.to_string();
            for end in 1..=parts.len() {
                self.add_ref(&name, format!("{name}.{}", parts[..end].join(".")));
            }
            if matches!(&it.left, TSTypeName::IdentifierReference(_)) {
                self.consume(&name);
            }
        } else if let TSTypeName::IdentifierReference(root) = left {
            self.push_member_paths(root.name.as_str(), &parts);
        }
        walk::walk_ts_qualified_name(self, it);
    }

    fn visit_ts_type_reference(&mut self, it: &TSTypeReference<'a>) {
        if let TSTypeName::IdentifierReference(name) = &it.type_name {
            self.type_name_ref(name.name.as_str());
        }
        walk::walk_ts_type_reference(self, it);
    }

    fn visit_ts_type_query(&mut self, it: &TSTypeQuery<'a>) {
        if let TSTypeQueryExprName::IdentifierReference(name) = &it.expr_name {
            self.type_name_ref(name.name.as_str());
        }
        walk::walk_ts_type_query(self, it);
    }

    fn visit_ts_import_type(&mut self, it: &TSImportType<'a>) {
        if let Some(specifier) = it.source.value.as_str() {
            let site = Site::new(it.source.span.start, true, Phase::Walk);
            self.add_import(specifier, None, None, None, How::Plain, site);
        }
        walk::walk_ts_import_type(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &oxc_ast::ast::IdentifierReference<'a>) {
        if self.is_namespace(it.name.as_str()) {
            *self.uses.entry(it.name.to_string()).or_default() += 1;
        }
    }

    fn visit_binding_identifier(&mut self, it: &oxc_ast::ast::BindingIdentifier<'a>) {
        *self.bindings.entry(it.name.to_string()).or_default() += 1;
    }
}

impl Collector<'_> {
    fn iterated(&mut self, right: &Expression) {
        if let Expression::Identifier(name) = right
            && self.is_namespace(name.name.as_str())
        {
            let name = name.name.to_string();
            self.add_opaque(&name);
            self.consume(&name);
        }
    }

    fn type_name_ref(&mut self, name: &str) {
        if self.locals.contains_key(name) {
            self.add_ref(name, name.to_string());
            self.consume(name);
        }
    }
}

fn bound(pattern: &BindingPattern) -> Option<(String, u32)> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => Some((id.name.to_string(), id.span.start)),
        _ => None,
    }
}

/// The text of an exported or imported name, a string name included.
fn export_name(name: &ModuleExportName) -> String {
    match name {
        ModuleExportName::IdentifierName(it) => it.name.to_string(),
        ModuleExportName::IdentifierReference(it) => it.name.to_string(),
        ModuleExportName::StringLiteral(it) => it.value.as_str().unwrap_or_default().to_string(),
    }
}

/// `getName` of `typescript/visitors/exports.ts`: only identifiers have a name.
fn identifier_name(name: &ModuleExportName) -> Option<String> {
    match name {
        ModuleExportName::IdentifierName(it) => Some(it.name.to_string()),
        ModuleExportName::IdentifierReference(it) => Some(it.name.to_string()),
        ModuleExportName::StringLiteral(_) => None,
    }
}

/// `getStringValue` of a module name: a string literal or a template literal without substitutions.
fn string_value(expression: &Expression) -> Option<String> {
    match expression {
        Expression::StringLiteral(literal) => literal.value.as_str().map(String::from),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            let cooked = template.quasis.first().and_then(|quasi| quasi.value.cooked.as_ref());
            cooked.and_then(|cooked| cooked.as_str().map(String::from))
        }
        _ => None,
    }
}

fn element_expression<'b, 'a>(element: &'b ArrayExpressionElement<'a>) -> Option<&'b Expression<'a>> {
    match element {
        ArrayExpressionElement::SpreadElement(_) | ArrayExpressionElement::Elision(_) => None,
        other => Some(other.to_expression()),
    }
}

/// `hasExplicitFunctionReturnType`.
fn has_return_type(expression: &Expression) -> bool {
    match expression {
        Expression::ArrowFunctionExpression(arrow) => arrow.return_type.is_some(),
        Expression::FunctionExpression(function) => function.return_type.is_some(),
        _ => false,
    }
}

fn spreads_import(object: &oxc_ast::ast::ObjectExpression, locals: &HashMap<String, Local>) -> bool {
    object.properties.iter().any(|property| match property {
        ObjectPropertyKind::SpreadProperty(spread) => {
            matches!(&spread.argument, Expression::Identifier(name) if locals.contains_key(name.name.as_str()))
        }
        ObjectPropertyKind::ObjectProperty(it) => {
            matches!(&it.value, Expression::ObjectExpression(inner) if spreads_import(inner, locals))
        }
    })
}

fn is_promise_all(expression: &Expression) -> bool {
    let Expression::CallExpression(call) = expression else { return false };
    let Expression::StaticMemberExpression(member) = &call.callee else { return false };
    let promise = matches!(&member.object, Expression::Identifier(object) if object.name == "Promise");
    promise && member.property.name == "all"
}

/// The assignments `handleExpressionStatement` reads as CommonJS exports in a JavaScript file.
fn is_commonjs_export(expression: &Expression) -> bool {
    let Expression::AssignmentExpression(assignment) = expression else { return false };
    let Some(member) = assignment.left.as_member_expression() else { return false };
    let mut object = member.object();
    while let Some(inner) = object.as_member_expression() {
        object = inner.object();
    }
    matches!(object, Expression::Identifier(root) if root.name == "exports" || root.name == "module")
}
