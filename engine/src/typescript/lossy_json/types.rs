//! What a written type says about a value, followed through names, members and other modules.
use crate::typescript::ParsedFile;
use crate::typescript::resolve::{Modules, note_unread, with_side_parsed};
use crate::typescript::row_fetches::find::{Module, export_name};
use oxc_ast::ast::{
    Declaration, PropertyKey, Statement, TSInterfaceDeclaration, TSSignature, TSType, TSTypeName,
    TSTypeOperatorOperator, TSTypeReference,
};
use std::collections::HashSet;
use std::path::Path;

const MAX_DEPTH: usize = 8;
const MAX_NAMES: usize = 200;
/// Types whose values JSON turns into a string or an empty object.
const LOST: [&str; 5] = ["Date", "Map", "Set", "ReadonlyMap", "ReadonlySet"];
const SAME_SHAPE: [&str; 7] = [
    "Array",
    "ReadonlyArray",
    "Readonly",
    "Required",
    "Partial",
    "NonNullable",
    "Promise",
];

/// A member that JSON cannot hold: how to get there, and what its type says it is.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Lost {
    pub path: Vec<String>,
    pub kind: &'static str,
}

struct Reading {
    lost: Vec<Lost>,
    path: Vec<String>,
    /// The names read so far, by their file, so that types that hold each other end.
    seen: HashSet<(String, String)>,
    /// The files searched for a name through what they export.
    searched: HashSet<(String, String)>,
    names: usize,
}

/// What a module declares under the name of a type.
enum Named<'b, 'a> {
    Alias(&'b TSType<'a>),
    Interface(&'b TSInterfaceDeclaration<'a>),
    Other,
}

fn declaration<'b, 'a>(statement: &'b Statement<'a>, name: &str) -> Option<Named<'b, 'a>> {
    let declared = match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        other => other.as_declaration(),
    };
    match declared? {
        Declaration::TSTypeAliasDeclaration(alias) if alias.id.name == name => {
            Some(if alias.type_parameters.is_some() {
                Named::Other
            } else {
                Named::Alias(&alias.type_annotation)
            })
        }
        Declaration::TSInterfaceDeclaration(found) if found.id.name == name => {
            Some(if found.type_parameters.is_some() {
                Named::Other
            } else {
                Named::Interface(found)
            })
        }
        Declaration::ClassDeclaration(found) if found.id.as_ref().is_some_and(|id| id.name == name) => {
            Some(Named::Other)
        }
        Declaration::TSEnumDeclaration(found) if found.id.name == name => Some(Named::Other),
        _ => None,
    }
}

/// `Date`, `Map<...>` and the like, as written.
fn is_lost(written: &TSType) -> bool {
    matches!(written, TSType::TSTypeReference(reference)
        if matches!(&reference.type_name, TSTypeName::IdentifierReference(name) if LOST.contains(&name.name.as_str())))
}

fn is_empty(written: &TSType) -> bool {
    matches!(
        written,
        TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_) | TSType::TSVoidKeyword(_)
    )
}

fn member_name(member: &TSSignature) -> Option<String> {
    let TSSignature::TSPropertySignature(property) = member else {
        return None;
    };
    match &property.key {
        PropertyKey::StaticIdentifier(key) => Some(key.name.to_string()),
        PropertyKey::StringLiteral(key) => key.value.as_str().map(str::to_string),
        _ => None,
    }
}

impl Reading {
    fn members(&mut self, module: Module, members: &[TSSignature]) {
        for member in members {
            let TSSignature::TSPropertySignature(property) = member else {
                continue;
            };
            let Some(name) = member_name(member) else { continue };
            let Some(annotation) = &property.type_annotation else {
                continue;
            };
            self.path.push(name);
            self.read(module, &annotation.type_annotation);
            self.path.pop();
        }
    }

    fn read(&mut self, module: Module, written: &TSType) {
        match written {
            TSType::TSParenthesizedType(inner) => self.read(module, &inner.type_annotation),
            TSType::TSArrayType(list) => self.read(module, &list.element_type),
            TSType::TSTypeOperatorType(operator) if operator.operator == TSTypeOperatorOperator::Readonly => {
                self.read(module, &operator.type_annotation);
            }
            TSType::TSUnionType(union) => {
                let direct = union.types.iter().any(is_lost);
                let honest = |each: &TSType| {
                    let text = matches!(each, TSType::TSStringKeyword(_) | TSType::TSAnyKeyword(_));
                    text || direct && !is_lost(each) && !is_empty(each)
                };
                if !union.types.iter().any(honest) {
                    union.types.iter().for_each(|each| self.read(module, each));
                }
            }
            TSType::TSIntersectionType(both) => both.types.iter().for_each(|each| self.read(module, each)),
            TSType::TSTypeLiteral(literal) => self.members(module, &literal.members),
            TSType::TSTypeReference(reference) => self.reference(module, reference),
            _ => {}
        }
    }

    fn reference(&mut self, module: Module, reference: &TSTypeReference) {
        let TSTypeName::IdentifierReference(name) = &reference.type_name else {
            return;
        };
        let name = name.name.as_str();
        self.names += 1;
        if self.names > MAX_NAMES || self.path.len() > MAX_DEPTH {
            return;
        }
        if self.named(module, name, 0) {
            return;
        }
        if let Some(kind) = LOST.iter().find(|kind| **kind == name) {
            self.lost.push(Lost {
                path: self.path.clone(),
                kind,
            });
        } else if let Some(arguments) = reference.type_arguments.as_deref() {
            let place = if name == "Record" {
                Some(1)
            } else {
                SAME_SHAPE.contains(&name).then_some(0)
            };
            if let Some(inner) = place.and_then(|place| arguments.params.get(place)) {
                self.read(module, inner);
            }
        }
    }

    /// Reads what a module says a name is. Whether it says anything.
    fn named(&mut self, module: Module, name: &str, hops: usize) -> bool {
        if let Some(found) = module
            .program
            .body
            .iter()
            .find_map(|statement| declaration(statement, name))
        {
            if !self.seen.insert((module.path.to_string(), name.to_string())) {
                return true;
            }
            match found {
                Named::Alias(alias) => self.read(module, alias),
                Named::Interface(found) => {
                    let (from, depth) = (self.lost.len(), self.path.len());
                    for base in &found.extends {
                        if let TSTypeName::IdentifierReference(base) = &base.type_name {
                            self.named(module, &base.name, hops);
                        }
                    }
                    let own: Vec<String> = found.body.body.iter().filter_map(member_name).collect();
                    let inherited = self.lost.split_off(from);
                    self.lost
                        .extend(inherited.into_iter().filter(|lost| !own.contains(&lost.path[depth])));
                    self.members(module, &found.body.body);
                }
                Named::Other => {}
            }
            return true;
        }
        match module.import(name) {
            Some((source, exported)) => {
                self.file(module, source, exported, hops + 1);
                true
            }
            None => false,
        }
    }

    fn file(&mut self, module: Module, source: &str, name: &str, hops: usize) -> bool {
        let Some(file) = Modules::shared()
            .followed(source, Path::new(module.path))
            .filter(|_| hops <= MAX_DEPTH)
        else {
            return false;
        };
        let path = file.to_string_lossy().into_owned();
        let Ok(text) = crate::engine::encoding::read_typescript(&file) else {
            note_unread(&file);
            return false;
        };
        let read = |parsed: &ParsedFile| self.exported(Module::of(parsed), name, hops);
        with_side_parsed(&path, &text, read).unwrap_or_else(|| {
            note_unread(&file);
            false
        })
    }

    fn exported(&mut self, module: Module, name: &str, hops: usize) -> bool {
        if !self.searched.insert((module.path.to_string(), name.to_string())) {
            return false;
        }
        for statement in &module.program.body {
            let (specifiers, source) = match statement {
                Statement::ExportNamedDeclaration(export) => (&export.specifiers, None),
                Statement::ExportFromDeclaration(export) => (&export.specifiers, export.source.value.as_str()),
                _ => continue,
            };
            let found = specifiers.iter().find(|each| export_name(&each.exported) == Some(name));
            if let Some(local) = found.and_then(|found| export_name(&found.local)) {
                return match source {
                    Some(source) => self.file(module, source, local, hops + 1),
                    None => self.named(module, local, hops + 1),
                };
            }
        }
        if self.named(module, name, hops) {
            return true;
        }
        module.program.body.iter().any(|statement| match statement {
            Statement::ExportAllDeclaration(export) if export.exported.is_none() => export
                .source
                .value
                .as_str()
                .is_some_and(|source| self.file(module, source, name, hops + 1)),
            _ => false,
        })
    }
}

/// The members of a type written in `module` that JSON cannot hold.
pub fn lost(module: Module, written: &TSType) -> Vec<Lost> {
    let mut reading = Reading {
        lost: Vec::new(),
        path: Vec::new(),
        seen: HashSet::new(),
        searched: HashSet::new(),
        names: 0,
    };
    reading.read(module, written);
    let mut told = HashSet::new();
    reading.lost.retain(|lost| told.insert(lost.clone()));
    reading.lost
}
