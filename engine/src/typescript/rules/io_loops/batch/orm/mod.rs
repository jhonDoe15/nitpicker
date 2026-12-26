//! `ormCall`: a method call on a TypeORM repository, a Prisma model delegate of a plain `PrismaClient`, an
//! ioredis `Redis` client or a node-redis client command, with the package version the project installs.
pub mod columns;
mod hooks;
pub mod prisma;
pub mod project_files;

use super::Ask;
use crate::behaviours::npm::package_version;
use crate::typescript::rules::effects::callees::declarations::{callee_declaration, container_name};
use crate::typescript::rules::held_scopes::owners::compiler_call;
use crate::typescript::rules::support::view::Node;
use crate::typescript::rules::typed::types::Types;
use crate::typescript::types::nodes::parse_handle;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind as k, object_flags, type_flags};
use columns::KeyColumn;
use project_files::project_dependencies;
use regex::Regex;
use std::sync::LazyLock;

pub const TYPEORM_PACKAGES: [&str; 2] = ["typeorm", "@n8n/typeorm"];
const PRISMA_PACKAGES: [&str; 2] = [".prisma/client", "@prisma/client"];
const REDIS_PACKAGES: [&str; 2] = ["@redis/client", "redis"];
const IOREDIS: &str = "ioredis";
const MAX_BASES: usize = 12;
static NODE_REDIS_COMMANDS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"/client/commands\.d\.ts$").expect("pattern"));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Orm {
    Typeorm,
    Prisma,
    Ioredis,
    NodeRedis,
}

pub struct OrmCall<'v> {
    pub orm: Orm,
    pub package: String,
    pub version: Option<String>,
    pub method: String,
    pub receiver: Node<'v>,
    pub entity: Option<Type>,
    pub model: Option<String>,
    pub declaration_file: String,
}

struct Found {
    orm: Orm,
    entity: Option<Type>,
    model: Option<String>,
}

impl Found {
    fn plain(orm: Orm) -> Found {
        Found {
            orm,
            entity: None,
            model: None,
        }
    }
}

fn object_flags_of(kind: &Type) -> u32 {
    if kind.flags & type_flags::OBJECT != 0 {
        kind.object_flags
    } else {
        0
    }
}

impl Types {
    /// `declaredPackage`: the package of the file that declares the type's symbol first.
    fn declared_package(&mut self, kind: &Type) -> Option<String> {
        let symbol = self.symbol(kind)?;
        let (_, _, path) = parse_handle(symbol.declarations.first()?)?;
        self.declaring_package(path)
    }

    fn is_named_client(&mut self, kind: &Type, name: &str, packages: &[&str]) -> bool {
        let named = self.symbol(kind).is_some_and(|symbol| symbol.name == name);
        named
            && self
                .declared_package(kind)
                .is_some_and(|package| packages.contains(&package.as_str()))
    }

    /// `repositoryEntity`: the entity type argument of the TypeORM `Repository` the type is or extends.
    fn repository_entity(&mut self, start: &Type) -> Option<Type> {
        let mut pending = vec![self.non_nullable(start)?];
        let mut at = 0;
        while let Some(kind) = pending.get(at).cloned() {
            at += 1;
            let package = self.declared_package(&kind);
            let repository = self.symbol(&kind).is_some_and(|symbol| symbol.name == "Repository");
            if repository && package.is_some_and(|package| TYPEORM_PACKAGES.contains(&package.as_str())) {
                let reference = object_flags_of(&kind) & object_flags::REFERENCE != 0;
                return if reference {
                    self.type_arguments(&kind).into_iter().next()
                } else {
                    None
                };
            }
            if pending.len() < MAX_BASES && object_flags_of(&kind) & object_flags::CLASS_OR_INTERFACE != 0 {
                pending.extend(self.base_types(&kind));
            }
        }
        None
    }
}

impl<'v> Ask<'_, '_, 'v> {
    fn type_of(&self, node: Node) -> Option<Type> {
        self.types.borrow_mut().type_at(node.start(), node.end())
    }

    fn found_of(&self, receiver: Node, file: &str, package: &str, owner: Option<&str>) -> Option<Found> {
        if TYPEORM_PACKAGES.contains(&package) && owner == Some("Repository") {
            let found = self.type_of(receiver)?;
            let entity = self.types.borrow_mut().repository_entity(&found)?;
            return Some(Found {
                orm: Orm::Typeorm,
                entity: Some(entity),
                model: None,
            });
        }
        if let Some(model) = owner
            .and_then(|owner| owner.strip_suffix("Delegate"))
            .filter(|_| PRISMA_PACKAGES.contains(&package))
        {
            let object = receiver
                .node("object")
                .filter(|_| receiver.is("MemberExpression") && !receiver.flag("computed"))?;
            let client = self.type_of(object)?;
            let plain = self
                .types
                .borrow_mut()
                .is_named_client(&client, "PrismaClient", &PRISMA_PACKAGES);
            return plain.then(|| Found {
                orm: Orm::Prisma,
                entity: None,
                model: Some(model.to_string()),
            });
        }
        if package == IOREDIS {
            let found = self.type_of(receiver)?;
            let mut types = self.types.borrow_mut();
            let kind = types.non_nullable(&found)?;
            return types
                .is_named_client(&kind, "Redis", &[IOREDIS])
                .then(|| Found::plain(Orm::Ioredis));
        }
        let command = REDIS_PACKAGES.contains(&package) && NODE_REDIS_COMMANDS.is_match(&file.replace('\\', "/"));
        command.then(|| Found::plain(Orm::NodeRedis))
    }

    /// `ormCall`.
    pub fn orm_call(&self, call: Node<'v>) -> Option<OrmCall<'v>> {
        let callee = call
            .node("callee")
            .filter(|callee| callee.is("MemberExpression") && !callee.flag("computed"))?;
        let receiver = callee.node("object")?;
        let (declaration, method) = {
            let mut types = self.types.borrow_mut();
            let compiler = compiler_call(&mut types, call)?;
            let name = compiler
                .child("expression")
                .filter(|callee| callee.is(k::PROPERTY_ACCESS_EXPRESSION))?
                .child("name")?;
            (callee_declaration(&mut types, &name)?, name.text()?)
        };
        let file = declaration.path.to_string();
        let package = self.types.borrow_mut().declaring_package(&file)?;
        let owner = container_name(&declaration);
        let found = self.found_of(receiver, &file, &package, owner.as_deref())?;
        let versioned = if found.orm == Orm::Prisma {
            "@prisma/client"
        } else {
            package.as_str()
        };
        let version = package_version(&file, versioned);
        Some(OrmCall {
            orm: found.orm,
            version,
            method,
            receiver,
            entity: found.entity,
            model: found.model,
            declaration_file: file,
            package,
        })
    }
}

impl Ask<'_, '_, '_> {
    /// `keyColumn`: the column a TypeORM entity property or a Prisma model field maps to.
    pub fn key_column(&self, orm: &OrmCall, property: &str) -> Option<KeyColumn> {
        match (orm.orm, &orm.entity, &orm.model) {
            (Orm::Typeorm, Some(entity), _) => {
                let dependencies = project_dependencies(self.context.file.path);
                self.types
                    .borrow_mut()
                    .typeorm_key_column(entity, property, &dependencies)
            }
            (Orm::Prisma, _, Some(model)) => {
                prisma::prisma_key(&prisma::prisma_schema(&orm.declaration_file)?, model, property)
            }
            _ => None,
        }
    }
}
