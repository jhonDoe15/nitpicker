//! TypeScript namespaces, module declarations and `import x = ...`: the `TSModuleDeclaration` and
//! `TSImportEqualsDeclaration` visitors of `typescript/visitors/walk.ts`, with `extractNamespaceMembers` and
//! `collectAugmentationRefs` of `typescript/ast-nodes.ts`.
use super::{Collector, DEFAULT, How, Local, Member};
use crate::typescript::knip::resolve::Found;
use crate::typescript::knip::unused_exports::imports::{Phase, Site};
use oxc_ast::ast::{
    BindingPattern, Declaration, Program, Statement, TSExternalModuleDeclaration, TSImportEqualsDeclaration,
    TSInterfaceHeritage, TSModuleBlock, TSModuleReference, TSNamespaceDeclaration, TSNamespaceDeclarationBody,
    TSTypeName, TSTypeReference,
};
use oxc_ast_visit::{Visit, walk};
use std::collections::HashSet;

/// `isExternalModule`; `None` when only a construct this port does not settle would make the file a module.
pub(super) fn is_module(program: &Program, text: &str) -> Option<bool> {
    let is_syntax = |statement: &Statement| match statement {
        Statement::TSImportEqualsDeclaration(import) => {
            matches!(import.module_reference, TSModuleReference::ExternalModuleReference(_))
        }
        Statement::TSExportAssignment(_) | Statement::TSNamespaceExportDeclaration(_) => false,
        other => other.is_module_declaration(),
    };
    let is_open = |statement: &Statement| {
        matches!(
            statement,
            Statement::TSExportAssignment(_) | Statement::TSNamespaceExportDeclaration(_)
        )
    };
    if program.body.iter().any(is_syntax) {
        return Some(true);
    }
    (!program.body.iter().any(is_open) && !text.contains("import.meta")).then_some(false)
}

impl Collector<'_> {
    /// `isInNamespace`: knip reads no exports inside a namespace or module declaration.
    pub(super) fn in_namespace(&self, start: u32, end: u32) -> bool {
        self.spaces.iter().any(|space| space.start <= start && end <= space.end)
    }

    /// `declare module './x' { ... }` in a module imports the types it names but does not declare from `./x`.
    pub(super) fn augmentation(&mut self, declaration: &TSExternalModuleDeclaration) {
        self.spaces.push(declaration.span);
        let names = declaration
            .body
            .as_ref()
            .map_or_else(Vec::new, |body| augmentation_refs(body));
        if names.is_empty() {
            return;
        }
        let Some(specifier) = declaration.id.value.as_str() else {
            return self.unsure("a module name");
        };
        match self.is_module {
            Some(true) => {}
            Some(false) => return,
            None => return self.unsure("a module declaration"),
        }
        if !matches!(
            self.modules.resolve(specifier, self.file),
            Found::File(_) | Found::Unsure
        ) {
            return;
        }
        for name in names {
            let site = Site::new(declaration.id.span.start, true, Phase::Walk);
            self.add_import(specifier, Some(&name), None, None, How::Plain, site);
        }
    }

    pub(super) fn import_equals(&mut self, import: &TSImportEqualsDeclaration) {
        match &import.module_reference {
            TSModuleReference::ExternalModuleReference(reference) => {
                let Some(specifier) = reference.expression.value.as_str() else {
                    return self.unsure("a module name");
                };
                let name = import.id.name.as_str();
                let site = Site::new(import.id.span.start, false, Phase::Walk);
                self.add_import(specifier, Some(DEFAULT), Some(name), None, How::Plain, site);
                if let Some(target) = self.target(specifier) {
                    let local = Local {
                        imported: DEFAULT.to_string(),
                        target,
                        namespace: false,
                        dynamic: false,
                    };
                    self.locals.insert(name.to_string(), local);
                }
            }
            TSModuleReference::QualifiedName(qualified) => {
                if let TSTypeName::IdentifierReference(left) = &qualified.left
                    && self.is_namespace(left.name.as_str())
                {
                    self.add_ref(left.name.as_str(), format!("{}.{}", left.name, qualified.right.name));
                }
            }
            TSModuleReference::IdentifierReference(_) => {}
        }
    }

    /// `extractNamespaceMembers`: the exports of a namespace, those of a nested one with its name in front.
    pub(super) fn namespace_members(&self, declaration: &TSNamespaceDeclaration, prefix: &str) -> Vec<Member> {
        let TSNamespaceDeclarationBody::TSModuleBlock(body) = &declaration.body else {
            return Vec::new();
        };
        let mut members: Vec<Member> = Vec::new();
        for statement in &body.body {
            let Statement::ExportDeclaration(export) = statement else {
                continue;
            };
            for (name, at) in declared_names(&export.declaration) {
                let name = format!("{prefix}{name}");
                let tags = self.tags.at(export.span.start);
                match members.iter_mut().find(|member| member.spot.name == name) {
                    Some(existing) => existing.tags.extend(tags),
                    None => {
                        let spot = self.lines.spot(self.text, &name, at);
                        members.push(Member {
                            spot,
                            tags,
                            refs_in_file: false,
                        });
                    }
                }
            }
            if let Declaration::TSNamespaceDeclaration(nested) = &export.declaration
                && is_plain(nested)
            {
                members.extend(self.namespace_members(nested, &format!("{prefix}{}.", nested.id.name)));
            }
        }
        members
    }
}

/// Whether the namespace is named by one identifier rather than `A.B`.
pub(super) fn is_plain(declaration: &TSNamespaceDeclaration) -> bool {
    matches!(declaration.body, TSNamespaceDeclarationBody::TSModuleBlock(_))
}

/// The plain names a declaration declares, without those of a namespace.
fn declared_names(declaration: &Declaration) -> Vec<(String, u32)> {
    if let Declaration::VariableDeclaration(variables) = declaration {
        let ids = variables
            .declarations
            .iter()
            .filter_map(|declarator| match &declarator.id {
                BindingPattern::BindingIdentifier(id) => Some((id.name.to_string(), id.span.start)),
                _ => None,
            });
        return ids.collect();
    }
    let id = match declaration {
        Declaration::FunctionDeclaration(it) => it.id.as_ref(),
        Declaration::ClassDeclaration(it) => it.id.as_ref(),
        Declaration::TSTypeAliasDeclaration(it) => Some(&it.id),
        Declaration::TSInterfaceDeclaration(it) => Some(&it.id),
        Declaration::TSEnumDeclaration(it) => Some(&it.id),
        Declaration::TSImportEqualsDeclaration(it) => Some(&it.id),
        _ => None,
    };
    id.map(|id| (id.name.to_string(), id.span.start)).into_iter().collect()
}

/// `collectAugmentationRefs`: the types the body names, in order, without those it declares itself.
fn augmentation_refs(body: &TSModuleBlock) -> Vec<String> {
    let mut declared: HashSet<String> = HashSet::new();
    for statement in &body.body {
        let declaration = match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            other => other.as_declaration(),
        };
        let Some(declaration) = declaration else { continue };
        declared.extend(declared_names(declaration).into_iter().map(|(name, _)| name));
        if let Declaration::TSNamespaceDeclaration(namespace) = declaration
            && is_plain(namespace)
        {
            declared.insert(namespace.id.name.to_string());
        }
    }
    let mut refs = TypeNames {
        declared,
        found: Vec::new(),
    };
    body.body.iter().for_each(|statement| refs.visit_statement(statement));
    refs.found
}

struct TypeNames {
    declared: HashSet<String>,
    found: Vec<String>,
}

impl TypeNames {
    fn add(&mut self, name: &TSTypeName) {
        if let TSTypeName::IdentifierReference(id) = name
            && !self.declared.contains(id.name.as_str())
            && !self.found.iter().any(|found| found == id.name.as_str())
        {
            self.found.push(id.name.to_string());
        }
    }
}

impl<'a> Visit<'a> for TypeNames {
    fn visit_ts_type_reference(&mut self, it: &TSTypeReference<'a>) {
        self.add(&it.type_name);
        walk::walk_ts_type_reference(self, it);
    }

    fn visit_ts_interface_heritage(&mut self, it: &TSInterfaceHeritage<'a>) {
        self.add(&it.type_name);
        walk::walk_ts_interface_heritage(self, it);
    }
}
