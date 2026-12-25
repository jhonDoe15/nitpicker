//! `typeormKeyColumn`: what the `@Column`, `@PrimaryColumn` or `@PrimaryGeneratedColumn` decorator of an entity
//! property says about matching rows by it: primary or unique, a string or number key, and whether the database
//! compares it exactly as JavaScript does.
use super::TYPEORM_PACKAGES;
use crate::typescript::rules::effects::packages::package_from_path;
use crate::typescript::rules::effects::views::At;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::rules::typed::versions::trees::decorators;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::{Symbol, Type};
use crate::typescript::types::tables::{kind as k, object_flags, type_flags};
use serde_json::json;
use std::collections::HashSet;

const GENERATED_COLUMN: &str = "PrimaryGeneratedColumn";
const INCREMENT: &str = "increment";
const COLUMNS: [&str; 3] = ["Column", "PrimaryColumn", GENERATED_COLUMN];
const RELATIONS: [&str; 6] = [
    "ManyToOne",
    "OneToOne",
    "OneToMany",
    "ManyToMany",
    "TreeParent",
    "TreeChildren",
];
const BANNED_OPTIONS: [&str; 9] = [
    "transformer",
    "array",
    "collation",
    "enum",
    "generatedType",
    "asExpression",
    "srid",
    "spatialFeatureType",
    "hstoreType",
];
const TEXT_TYPES: [&str; 4] = ["varchar", "character varying", "text", "string"];
const NUMBER_TYPES: [&str; 7] = ["int", "integer", "int2", "int4", "smallint", "mediumint", "tinyint"];
const CASE_FOLDING_DRIVERS: [&str; 5] = ["mysql", "mysql2", "mariadb", "mssql", "tedious"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scalar {
    String,
    Number,
}

pub struct KeyColumn {
    pub primary: bool,
    pub unique: bool,
    pub scalar: Scalar,
    pub comparable: bool,
}

#[derive(Default)]
struct Draft {
    kind: Option<String>,
    strategy: Option<String>,
    unique: bool,
    primary: bool,
    inexact: bool,
}

fn text_of(node: &At) -> Option<String> {
    (node.is(k::STRING_LITERAL) || node.is(k::NO_SUBSTITUTION_TEMPLATE_LITERAL))
        .then(|| node.text())
        .flatten()
}

fn flag_of(node: &At) -> Option<bool> {
    match node.kind() {
        k::TRUE_KEYWORD => Some(true),
        k::FALSE_KEYWORD => Some(false),
        _ => None,
    }
}

fn apply_option(draft: &mut Draft, name: &str, value: &At) -> bool {
    if BANNED_OPTIONS.contains(&name) {
        draft.inexact = true;
        return true;
    }
    match name {
        "type" => {
            draft.kind = text_of(value).map(|text| text.to_lowercase());
            draft.kind.is_some()
        }
        "unique" | "primary" => {
            let flag = flag_of(value);
            *(if name == "unique" {
                &mut draft.unique
            } else {
                &mut draft.primary
            }) = flag == Some(true);
            flag.is_some()
        }
        "generated" => {
            draft.strategy = if flag_of(value) == Some(true) {
                Some(INCREMENT.to_string())
            } else {
                text_of(value)
            };
            draft.strategy.is_some()
        }
        _ => true,
    }
}

fn read_object(draft: &mut Draft, object: &At) -> bool {
    object.listed("properties").iter().all(|property| {
        let name = property
            .child("name")
            .filter(|name| name.is(k::IDENTIFIER) || name.is(k::STRING_LITERAL))
            .and_then(|name| name.text());
        match (property.is(k::PROPERTY_ASSIGNMENT), name, property.child("initializer")) {
            (true, Some(name), Some(value)) => apply_option(draft, &name, &value),
            _ => false,
        }
    })
}

fn read_arguments(draft: &mut Draft, name: &str, arguments: &[At]) -> bool {
    arguments.iter().all(|argument| match text_of(argument) {
        Some(text) if name == GENERATED_COLUMN => {
            draft.strategy = Some(text.to_lowercase());
            true
        }
        Some(text) => {
            draft.kind = Some(text.to_lowercase());
            true
        }
        None => argument.is(k::OBJECT_LITERAL_EXPRESSION) && read_object(draft, argument),
    })
}

fn decorators_of(node: &At) -> Vec<At> {
    decorators(&node.table, node.index)
        .into_iter()
        .map(|index| node.to(index))
        .collect()
}

fn is_exact_type(scalar: Scalar, kind: Option<&str>, dependencies: &HashSet<String>) -> bool {
    let allowed: &[&str] = if scalar == Scalar::String {
        &TEXT_TYPES
    } else {
        &NUMBER_TYPES
    };
    let fits = kind.is_none_or(|kind| allowed.contains(&kind));
    fits && !(scalar == Scalar::String && CASE_FOLDING_DRIVERS.iter().any(|name| dependencies.contains(*name)))
}

fn scalar_of(kind: &Type) -> Option<Scalar> {
    if kind.flags & type_flags::STRING != 0 {
        return Some(Scalar::String);
    }
    (kind.flags & type_flags::NUMBER != 0).then_some(Scalar::Number)
}

impl Types {
    /// `typeormName`: the name of what a decorator calls, when TypeORM declares it.
    pub(crate) fn typeorm_name(&mut self, decorator: &At) -> Option<String> {
        let call = decorator
            .child("expression")
            .filter(|call| call.is(k::CALL_EXPRESSION))?;
        let expression = call.child("expression")?;
        let callee = if expression.is(k::PROPERTY_ACCESS_EXPRESSION) {
            expression.child("name")?
        } else {
            expression
        };
        let symbol = self.symbol_at_handle(&callee.handle());
        let symbol = self.unaliased(symbol)?;
        let (_, _, path) = parse_handle(symbol.declarations.first()?)?;
        package_from_path(path)
            .filter(|package| TYPEORM_PACKAGES.contains(&package.as_str()))
            .map(|_| symbol.name.clone())
    }

    fn column_draft(&mut self, declaration: &At) -> Option<Draft> {
        let mut found = Vec::new();
        for decorator in decorators_of(declaration) {
            if let Some(name) = self
                .typeorm_name(&decorator)
                .filter(|name| COLUMNS.contains(&name.as_str()))
            {
                found.push((decorator, name));
            }
        }
        let (decorator, name) = found.pop().filter(|_| found.is_empty())?;
        let mut draft = Draft::default();
        let call = decorator
            .child("expression")
            .filter(|call| call.is(k::CALL_EXPRESSION))?;
        if !read_arguments(&mut draft, &name, &call.listed("arguments")) {
            return None;
        }
        draft.primary = draft.primary || name != "Column";
        if name == GENERATED_COLUMN {
            draft.inexact = draft.inexact || draft.strategy.as_deref().unwrap_or(INCREMENT) != INCREMENT;
        } else if draft.strategy.is_some() {
            draft.inexact = true;
        }
        Some(draft)
    }

    fn column_properties(&mut self, entity: &Type) -> Vec<(String, At)> {
        let mut found = Vec::new();
        for symbol in self.properties(entity) {
            let Some(declaration) = symbol
                .value_declaration
                .as_deref()
                .and_then(|handle| At::of(self, handle))
            else {
                continue;
            };
            if declaration.is(k::PROPERTY_DECLARATION) {
                found.push((symbol.name.clone(), declaration));
            }
        }
        found
    }

    fn primary_names(&mut self, entity: &Type) -> Vec<String> {
        let mut names = Vec::new();
        for (name, declaration) in self.column_properties(entity) {
            if self.column_draft(&declaration).is_some_and(|draft| draft.primary) {
                names.push(name);
            }
        }
        names
    }

    /// `primaryProperty`: the entity's one primary column property.
    pub(crate) fn primary_property(&mut self, entity: &Type) -> Option<String> {
        let mut names = self.primary_names(entity);
        names.pop().filter(|_| names.is_empty())
    }

    fn unique_by_class(&mut self, declaration: &At, property: &str) -> bool {
        let Some(owner) = declaration.parent() else {
            return false;
        };
        decorators_of(&owner).iter().any(|decorator| {
            if self.typeorm_name(decorator).as_deref() != Some("Unique") {
                return false;
            }
            let arguments = decorator
                .child("expression")
                .filter(|call| call.is(k::CALL_EXPRESSION))
                .map(|call| call.listed("arguments"))
                .unwrap_or_default();
            arguments
                .iter()
                .filter(|argument| argument.is(k::ARRAY_LITERAL_EXPRESSION))
                .any(|columns| {
                    let elements = columns.listed("elements");
                    elements.len() == 1
                        && elements
                            .iter()
                            .all(|element| text_of(element).as_deref() == Some(property))
                })
        })
    }

    pub(crate) fn symbol_type_at_declaration(&mut self, symbol: &Symbol, declaration: &At) -> Option<Type> {
        let found: Result<Option<Type>, String> = self.session.ask(
            "getTypeOfSymbolAtLocation",
            json!({ "symbol": symbol.id, "location": declaration.handle() }),
        );
        self.answered(found)
    }

    /// `typeormKeyColumn`.
    pub(crate) fn typeorm_key_column(
        &mut self,
        entity: &Type,
        property: &str,
        dependencies: &HashSet<String>,
    ) -> Option<KeyColumn> {
        let symbol = self.property(entity, property)?;
        let declaration = symbol
            .value_declaration
            .as_deref()
            .and_then(|handle| At::of(self, handle))
            .filter(|declaration| declaration.is(k::PROPERTY_DECLARATION))?;
        let draft = self.column_draft(&declaration);
        let kind = self.symbol_type_at_declaration(&symbol, &declaration);
        let (draft, scalar) = (draft?, scalar_of(&kind?)?);
        let primary = draft.primary && self.primary_names(entity).len() == 1;
        let unique = draft.unique || self.unique_by_class(&declaration, property);
        let comparable = !draft.inexact && is_exact_type(scalar, draft.kind.as_deref(), dependencies);
        Some(KeyColumn {
            primary,
            unique,
            scalar,
            comparable,
        })
    }

    fn related_types(&mut self, kind: &Type) -> Vec<Type> {
        let mut found = Vec::new();
        for member in self.batch_members(kind) {
            let reference =
                member.flags & type_flags::OBJECT != 0 && member.object_flags & object_flags::REFERENCE != 0;
            let arguments = if reference {
                self.type_arguments(&member)
            } else {
                Vec::new()
            };
            found.push(member);
            found.extend(arguments);
        }
        found
    }

    /// `isSelfReferencing`: a relation property of the entity holds the entity itself.
    pub(crate) fn is_self_referencing(&mut self, entity: &Type) -> bool {
        let own = self.symbol(entity).map(|symbol| symbol.id);
        for (name, declaration) in self.column_properties(entity) {
            let relation = decorators_of(&declaration).iter().any(|decorator| {
                self.typeorm_name(decorator)
                    .is_some_and(|name| RELATIONS.contains(&name.as_str()))
            });
            let Some(symbol) = self.property(entity, &name).filter(|_| relation) else {
                continue;
            };
            let Some(kind) = self.symbol_type_at_declaration(&symbol, &declaration) else {
                continue;
            };
            if self
                .related_types(&kind)
                .iter()
                .any(|candidate| self.symbol(candidate).map(|symbol| symbol.id) == own)
            {
                return true;
            }
        }
        false
    }
}
