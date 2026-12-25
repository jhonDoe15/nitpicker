//! `typeormLookup` and `prismaLookup`: which finders batch into which (`findOneBy`/`findBy` into `findBy`,
//! `findOne`/`find` into `find`, Prisma `findUnique`/`findFirst`/`findMany` into `findMany`), with the options each
//! may carry and the printed row type of the map.
use super::plan::{Lookup, LookupPlan, Site, select_includes, value_of};
use crate::behaviours::npm::package_version;
use crate::typescript::rules::io_loops::batch::Ask;
use crate::typescript::rules::io_loops::batch::loops::result_uses::ResultKind;
use crate::typescript::rules::io_loops::batch::orm::OrmCall;
use crate::typescript::rules::io_loops::batch::orm::project_files::{is_at_least, is_modern_typeorm};
use crate::typescript::rules::io_loops::batch::text::is_typescript_file;
use crate::typescript::rules::support::view::Node;
use crate::typescript::types::server::Type;
use crate::typescript::types::tables::{kind as k, object_flags, type_flags};
use regex::Regex;
use std::sync::LazyLock;

const TYPEORM_OPTIONS: [&str; 6] = [
    "where",
    "select",
    "relations",
    "order",
    "withDeleted",
    "loadEagerRelations",
];
const PRISMA_ROW_OPTIONS: [&str; 3] = ["where", "select", "include"];
const PRISMA_LIST_OPTIONS: [&str; 4] = ["where", "select", "include", "orderBy"];
const NO_MIDDLEWARE_MAJOR: u64 = 6;
static EXTENSIONS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\$extends|\$use(?:[^A-Za-z0-9_]|$)").expect("pattern"));

/// `hasNoMiddleware`: Prisma 6 or later, where `$use` middleware is gone.
pub fn has_no_middleware(orm: &OrmCall) -> bool {
    let version = orm
        .version
        .clone()
        .or_else(|| package_version(&orm.declaration_file, "prisma"));
    is_at_least(version.as_deref(), NO_MIDDLEWARE_MAJOR, 0)
}

/// `EXTENSIONS.test(text)`: the file extends the client or adds middleware.
pub fn extends_client(text: &str) -> bool {
    EXTENSIONS.is_match(text)
}

fn single_object<'v>(call: Node<'v>) -> Option<(Node<'v>, Node<'v>)> {
    let arguments = call.list("arguments");
    let argument = arguments
        .first()
        .copied()
        .flatten()
        .filter(|argument| arguments.len() == 1 && argument.is("ObjectExpression"))?;
    let callee = call.node("callee").filter(|callee| callee.is("MemberExpression"))?;
    Some((argument, callee))
}

impl<'v> Ask<'_, '_, 'v> {
    fn printed_at_call(&self, kind: &Type, call: Node) -> Option<String> {
        let mut types = self.types.borrow_mut();
        let handle = types.handle_at(Some(k::CALL_EXPRESSION), call.start(), call.end())?;
        types.printed_type(kind, &handle)
    }

    fn typeorm_value_type(&self, site: &Site<'_, 'v>, kind: ResultKind) -> Option<String> {
        let entity = site
            .orm
            .entity
            .as_ref()
            .filter(|_| is_typescript_file(self.context.file.path))?;
        let text = self.printed_at_call(entity, site.call)?;
        Some(if kind == ResultKind::Row {
            text
        } else {
            format!("{text}[]")
        })
    }

    /// `typeormLookup`.
    pub fn typeorm_lookup(&self, site: &Site<'_, 'v>) -> Option<Lookup<'v>> {
        let method = site.orm.method.as_str();
        let by_form = matches!(method, "findOneBy" | "findBy");
        let rename = match method {
            "findOneBy" | "findBy" => "findBy",
            "findOne" | "find" => "find",
            _ => return None,
        };
        if site.orm.entity.is_none() || !is_modern_typeorm(site.orm.version.as_deref()) {
            return None;
        }
        let (argument, callee) = single_object(site.call)?;
        let condition = if by_form {
            Some(argument)
        } else {
            value_of(argument, "where")
        };
        let keyed = self.keyed_where(site.found, &site.repeated, condition);
        let key = keyed.as_ref().map(|keyed| keyed.key_name.clone()).unwrap_or_default();
        let options_fit = by_form
            || (self.options_allowed(&site.repeated, argument, &TYPEORM_OPTIONS)
                && select_includes(value_of(argument, "select"), &key));
        let kind = if matches!(method, "findOneBy" | "findOne") {
            ResultKind::Row
        } else {
            ResultKind::List
        };
        let plan = LookupPlan {
            callee,
            keyed,
            kind,
            rename,
            options_fit,
            key_text: |name, part| format!("{name}: In({part})"),
        };
        self.resolved_lookup(site, plan, |ask| ask.typeorm_value_type(site, kind))
    }

    fn prisma_value_type(&self, site: &Site<'_, 'v>, kind: ResultKind) -> Option<String> {
        if !is_typescript_file(self.context.file.path) {
            return None;
        }
        let awaited = site.declarator.node("init")?;
        let element = {
            let mut types = self.types.borrow_mut();
            let found = types.type_at(awaited.start(), awaited.end())?;
            match kind {
                ResultKind::Row => types.non_nullable(&found)?,
                ResultKind::List => {
                    let reference =
                        found.flags & type_flags::OBJECT != 0 && found.object_flags & object_flags::REFERENCE != 0;
                    if !(types.is_array_type(&found) && reference) {
                        return None;
                    }
                    types.type_arguments(&found).into_iter().next()?
                }
            }
        };
        let text = self.printed_at_call(&element, site.call)?;
        Some(if kind == ResultKind::Row {
            text
        } else {
            format!("Array<{text}>")
        })
    }

    /// `prismaLookup`.
    pub fn prisma_lookup(&self, site: &Site<'_, 'v>) -> Option<Lookup<'v>> {
        let method = site.orm.method.as_str();
        let kind = if matches!(method, "findUnique" | "findFirst") {
            ResultKind::Row
        } else {
            ResultKind::List
        };
        if (kind == ResultKind::List && method != "findMany") || !has_no_middleware(site.orm) {
            return None;
        }
        let (argument, callee) = single_object(site.call)?;
        if extends_client(self.text) {
            return None;
        }
        let keyed = self.keyed_where(site.found, &site.repeated, value_of(argument, "where"));
        let allowed: &[&str] = if kind == ResultKind::Row {
            &PRISMA_ROW_OPTIONS
        } else {
            &PRISMA_LIST_OPTIONS
        };
        let options_fit = keyed.as_ref().is_some_and(|keyed| {
            self.options_allowed(&site.repeated, argument, allowed)
                && select_includes(value_of(argument, "select"), &keyed.key_name)
        });
        let plan = LookupPlan {
            callee,
            keyed,
            kind,
            rename: "findMany",
            options_fit,
            key_text: |name, part| format!("{name}: {{ in: {part} }}"),
        };
        self.resolved_lookup(site, plan, |ask| ask.prisma_value_type(site, kind))
    }
}
