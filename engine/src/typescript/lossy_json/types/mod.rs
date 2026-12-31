//! What a written type says about a value, followed through names, members and other modules.
mod classes;
mod models;
mod names;
mod shapes;

use crate::typescript::row_fetches::find::Module;
use oxc_ast::ast::{
    Class, Declaration, PropertyKey, Statement, TSInterfaceDeclaration, TSSignature, TSType, TSTypeName,
    TSTypeOperatorOperator, TSTypeParameterDeclaration, TSTypeReference,
};
use std::collections::{HashMap, HashSet};

const MAX_DEPTH: usize = 8;
const MAX_NAMES: usize = 200;
/// Types whose values JSON turns into a string or an object without methods.
const LOST: [&str; 9] = [
    "Date",
    "Map",
    "Set",
    "ReadonlyMap",
    "ReadonlySet",
    "URL",
    "RegExp",
    "Uint8Array",
    "Buffer",
];
/// The kind of a method of a class.
pub const METHOD: &str = "method";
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
    /// What the parameters of the generic types being read stand for.
    bound: HashMap<String, Vec<Lost>>,
}

/// What a module declares under the name of a type.
enum Named<'b, 'a> {
    Alias(&'b TSType<'a>, Vec<&'b str>),
    Interface(&'b TSInterfaceDeclaration<'a>, Vec<&'b str>),
    Class(&'b Class<'a>),
    Other,
}

fn parameters<'b>(declared: Option<&'b TSTypeParameterDeclaration>) -> Vec<&'b str> {
    let all = declared.into_iter().flat_map(|declared| &declared.params);
    all.map(|each| each.name.name.as_str()).collect()
}

fn declaration<'b, 'a>(statement: &'b Statement<'a>, name: &str) -> Option<Named<'b, 'a>> {
    let declared = match statement {
        Statement::ExportDeclaration(export) => Some(&export.declaration),
        other => other.as_declaration(),
    };
    match declared? {
        Declaration::TSTypeAliasDeclaration(alias) if alias.id.name == name => Some(Named::Alias(
            &alias.type_annotation,
            parameters(alias.type_parameters.as_deref()),
        )),
        Declaration::TSInterfaceDeclaration(found) if found.id.name == name => {
            Some(Named::Interface(found, parameters(found.type_parameters.as_deref())))
        }
        Declaration::ClassDeclaration(found) if found.id.as_ref().is_some_and(|id| id.name == name) => {
            Some(Named::Class(found))
        }
        Declaration::TSEnumDeclaration(found) if found.id.name == name => Some(Named::Other),
        _ => None,
    }
}

/// `Date`, `Map<...>`, `bigint` and the like, as written.
fn is_lost(written: &TSType) -> bool {
    matches!(written, TSType::TSBigIntKeyword(_))
        || matches!(written, TSType::TSTypeReference(reference)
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
    fn add(&mut self, kind: &'static str) {
        self.lost.push(Lost {
            path: self.path.clone(),
            kind,
        });
    }

    fn at(&mut self, module: Module, name: String, written: &TSType) {
        self.path.push(name);
        self.read(module, written);
        self.path.pop();
    }

    fn members(&mut self, module: Module, members: &[TSSignature]) {
        for member in members {
            match member {
                TSSignature::TSPropertySignature(property) => {
                    let Some(name) = member_name(member) else { continue };
                    if let Some(annotation) = &property.type_annotation {
                        self.at(module, name, &annotation.type_annotation);
                    }
                }
                TSSignature::TSIndexSignature(index) => self.read(module, &index.type_annotation.type_annotation),
                _ => {}
            }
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
            TSType::TSBigIntKeyword(_) => self.add("bigint"),
            TSType::TSTupleType(tuple) => self.tuple(module, tuple),
            TSType::TSIndexedAccessType(access) => self.indexed(module, access),
            TSType::TSTypeQuery(query) => self.queried(module, query),
            _ => {}
        }
    }

    fn reference(&mut self, module: Module, reference: &TSTypeReference) {
        let name = match &reference.type_name {
            TSTypeName::IdentifierReference(name) => name.name.as_str(),
            TSTypeName::QualifiedName(qualified) => return self.qualified(module, qualified, reference),
            TSTypeName::ThisExpression(_) => return,
        };
        self.names += 1;
        if self.names > MAX_NAMES || self.path.len() > MAX_DEPTH {
            return;
        }
        if let Some(bound) = self.bound.get(name) {
            let spliced = bound.clone().into_iter().map(|lost| Lost {
                path: self.path.iter().cloned().chain(lost.path).collect(),
                kind: lost.kind,
            });
            return self.lost.extend(spliced.collect::<Vec<_>>());
        }
        let arguments = reference.type_arguments.as_deref();
        if self.library_type(module, name, arguments) {
            return;
        }
        let given: Vec<Vec<Lost>> = arguments
            .into_iter()
            .flat_map(|arguments| &arguments.params)
            .map(|argument| self.apart(module, argument))
            .collect();
        if self.named(module, name, &given, 0) {
            return;
        }
        if let Some(kind) = LOST.iter().find(|kind| **kind == name) {
            self.add(kind);
        } else {
            self.utility(module, name, arguments);
        }
    }

    /// What a type says, with paths from the type itself.
    fn apart(&mut self, module: Module, written: &TSType) -> Vec<Lost> {
        let path = std::mem::take(&mut self.path);
        let from = self.lost.len();
        let (seen, searched) = (self.seen.clone(), self.searched.clone());
        self.read(module, written);
        self.seen = seen;
        self.searched = searched;
        self.path = path;
        self.lost.split_off(from)
    }

    fn declared(&mut self, module: Module, found: Named, given: &[Vec<Lost>], hops: usize) {
        let bind = |names: Vec<&str>| {
            let values = given.iter().cloned().chain(std::iter::repeat(Vec::new()));
            names.into_iter().map(str::to_string).zip(values).collect()
        };
        match found {
            Named::Alias(alias, names) => {
                let outer = std::mem::replace(&mut self.bound, bind(names));
                self.read(module, alias);
                self.bound = outer;
            }
            Named::Interface(found, names) => {
                let outer = std::mem::replace(&mut self.bound, bind(names));
                let (from, depth) = (self.lost.len(), self.path.len());
                for base in &found.extends {
                    if let TSTypeName::IdentifierReference(base) = &base.type_name {
                        self.named(module, &base.name, &[], hops);
                    }
                }
                let own: Vec<String> = found.body.body.iter().filter_map(member_name).collect();
                let inherited = self.lost.split_off(from);
                self.lost.extend(
                    inherited
                        .into_iter()
                        .filter(|lost| lost.path.get(depth).is_none_or(|name| !own.contains(name))),
                );
                self.members(module, &found.body.body);
                self.bound = outer;
            }
            Named::Class(class) => self.class(module, class, hops),
            Named::Other => {}
        }
    }
}

/// The members of a type written in `module` that JSON cannot hold, where `bound` says what the parameters of a
/// generic function around it stand for.
pub fn lost_bound(module: Module, written: &TSType, bound: HashMap<String, Vec<Lost>>) -> Vec<Lost> {
    let mut reading = Reading {
        lost: Vec::new(),
        path: Vec::new(),
        seen: HashSet::new(),
        searched: HashSet::new(),
        names: 0,
        bound,
    };
    reading.read(module, written);
    let mut told = HashSet::new();
    reading.lost.retain(|lost| told.insert(lost.clone()));
    reading.lost
}

pub fn lost(module: Module, written: &TSType) -> Vec<Lost> {
    lost_bound(module, written, HashMap::new())
}
