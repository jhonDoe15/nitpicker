//! `query-logging-fix.mts`: the `quiet` suggestion of `no-orm-query-logging`, which turns query logging off in the
//! options of an ORM the file imports, or adds `logging: false` to a Sequelize set-up that logs by default.
pub mod values;

use super::modules::{Family, ModuleScope, orm_family_of, root_name};
use super::options::{factory_call, is_env_read};
use crate::typescript::rules::Context;
use crate::typescript::rules::security_values::{is_true, unwrapped};
use crate::typescript::rules::support::fixes::Edit;
use crate::typescript::rules::support::fixes::edits::{
    adding_property, appending_argument, has_comment_in, is_plain_object, key_name,
};
use crate::typescript::rules::support::view::{Node, Value};

const LOGGING_OFF: &str = "logging: false";
const POSITIONAL_ARITY: usize = 3;

#[derive(Clone, Copy, PartialEq)]
enum Bound {
    Orm(Family),
    Prisma,
}

const IMPORTED: [(&str, Bound); 10] = [
    ("DataSource", Bound::Orm(Family::TypeOrm)),
    ("createConnection", Bound::Orm(Family::TypeOrm)),
    ("TypeOrmModule", Bound::Orm(Family::TypeOrm)),
    ("Sequelize", Bound::Orm(Family::Sequelize)),
    ("SequelizeModule", Bound::Orm(Family::Sequelize)),
    ("MikroORM", Bound::Orm(Family::MikroOrm)),
    ("defineConfig", Bound::Orm(Family::MikroOrm)),
    ("MikroOrmModule", Bound::Orm(Family::MikroOrm)),
    ("drizzle", Bound::Orm(Family::Drizzle)),
    ("PrismaClient", Bound::Prisma),
];

/// `boundFamily`: the ORM whose export the callee's root name imports.
fn bound_family(scope: &ModuleScope, callee: Node) -> Option<Bound> {
    let binding = scope.binding(&root_name(callee)?)?;
    let imported = binding.imported.as_deref()?;
    let family = IMPORTED
        .iter()
        .find(|(name, _)| *name == imported)
        .map(|(_, family)| *family)?;
    let from_package = match family {
        Bound::Prisma => binding.source.starts_with("@prisma/"),
        Bound::Orm(family) => orm_family_of(&binding.source) == Some(family),
    };
    from_package.then_some(family)
}

fn super_class_of(node: Node) -> Option<Node> {
    let owner = node
        .ancestors()
        .find(|ancestor| matches!(ancestor.kind(), "ClassDeclaration" | "ClassExpression"))?;
    owner.node("superClass")
}

/// `optionsFamily`: the ORM whose call or construction takes the object as an argument.
fn options_family(scope: &ModuleScope, object: Node) -> Option<Bound> {
    let call = object
        .parent()
        .filter(|call| matches!(call.kind(), "NewExpression" | "CallExpression"))?;
    if !call.list("arguments").contains(&Some(object)) {
        return None;
    }
    let callee = call.node("callee")?;
    if callee.is("Super") {
        return bound_family(scope, unwrapped(super_class_of(call)?));
    }
    bound_family(scope, unwrapped(callee))
}

fn is_default_logger(scope: &ModuleScope, value: Node) -> bool {
    let callee = value
        .node("callee")
        .filter(|callee| value.is("NewExpression") && callee.is("Identifier"));
    let binding = callee.and_then(|callee| scope.binding(&callee.name()?));
    value.list("arguments").is_empty()
        && binding.is_some_and(|binding| {
            binding.imported.as_deref() == Some("DefaultLogger")
                && orm_family_of(&binding.source) == Some(Family::Drizzle)
        })
}

fn drizzle_logger(context: &Context, scope: &ModuleScope, value: Node) -> Option<Edit> {
    let quiet = is_true(value) || is_default_logger(scope, value);
    (quiet && !has_comment_in(context, value.start(), value.end()))
        .then(|| Edit::replace(value.start(), value.end(), "false"))
}

fn by_family(context: &Context, scope: &ModuleScope, (family, key): (Bound, &str), value: Node) -> Option<Edit> {
    match (key, family) {
        ("logging", Bound::Orm(Family::TypeOrm)) => values::typeorm_logging(context, value),
        ("logging", Bound::Orm(Family::Sequelize)) => values::sequelize_logging(context, value),
        ("logQueryParameters", Bound::Orm(Family::TypeOrm | Family::Sequelize)) => values::switched_off(context, value),
        ("debug", Bound::Orm(Family::MikroOrm)) => values::mikro_debug(context, value),
        ("log", Bound::Prisma) => values::prisma_log(context, value),
        ("logger", Bound::Orm(Family::Drizzle)) => drizzle_logger(context, scope, value),
        _ => None,
    }
}

/// `propertyFix`.
pub fn property_fix(context: &Context, scope: &ModuleScope, property: Node) -> Option<Edit> {
    let object = property.parent().filter(|object| object.is("ObjectExpression"))?;
    let key = key_name(property)?;
    if !is_plain_object(Some(object)) || property.flag("shorthand") || property.flag("method") {
        return None;
    }
    let family = options_family(scope, object)?;
    by_family(context, scope, (family, &key), property.node("value")?)
}

fn is_string_argument(node: Node) -> bool {
    (node.is("Literal") && matches!(node.get("value"), Value::Text(..)))
        || node.is("TemplateLiteral")
        || is_env_read(node)
}

fn sequelize_arguments(context: &Context, call: Node) -> Option<Edit> {
    let arguments = call.list("arguments");
    let last = arguments.last().copied().flatten();
    let off = format!("{{ {LOGGING_OFF} }}");
    if arguments.len() == POSITIONAL_ARITY {
        return appending_argument(context, call, &off);
    }
    if let Some(last) = last.filter(|last| last.is("ObjectExpression")) {
        return is_plain_object(Some(last))
            .then(|| adding_property(context, last, LOGGING_OFF))
            .flatten();
    }
    (arguments.len() == 1 && last.is_some_and(is_string_argument))
        .then(|| appending_argument(context, call, &off))
        .flatten()
}

/// `constructionFix`: `new Sequelize(...)` or `SequelizeModule.forRoot(...)`.
pub fn construction_fix(context: &Context, scope: &ModuleScope, call: Node) -> Option<Edit> {
    let callee = unwrapped(call.node("callee")?);
    let property = callee
        .node("property")
        .filter(|property| callee.is("MemberExpression") && !callee.flag("computed") && property.is("Identifier"));
    let is_root =
        call.is("CallExpression") && property.is_some_and(|property| property.name().as_deref() == Some("forRoot"));
    if bound_family(scope, callee) != Some(Bound::Orm(Family::Sequelize)) || !(is_root || call.is("NewExpression")) {
        return None;
    }
    sequelize_arguments(context, call)
}

/// `factoryFix`: the object a `useFactory` of `SequelizeModule.forRootAsync` returns, when it is its only return.
pub fn factory_fix(context: &Context, scope: &ModuleScope, object: Node) -> Option<Edit> {
    let call = factory_call(object)?;
    let returned = object.parent().filter(|parent| parent.is("ReturnStatement"));
    let function = returned.and_then(|returned| returned.parent()?.parent());
    let single =
        function.is_none_or(|function| function.subtree().filter(|node| node.is("ReturnStatement")).count() == 1);
    if !single || bound_family(scope, call.node("callee")?) != Some(Bound::Orm(Family::Sequelize)) {
        return None;
    }
    is_plain_object(Some(object))
        .then(|| adding_property(context, object, LOGGING_OFF))
        .flatten()
}
