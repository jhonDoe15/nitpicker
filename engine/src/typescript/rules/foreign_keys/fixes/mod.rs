//! `indexFix` (`fixes/foreign-keys/index-fix.mts`): `@Index()` on a TypeORM relation, `index: true` on a MikroORM one.
mod migration_signals;

use super::schema::Store;
use crate::typescript::rules::Context;
use crate::typescript::rules::support::fixes::edits::{
    adding_property, appending_argument, is_plain_object, key_name, text_of,
};
use crate::typescript::rules::support::fixes::imports::Importer;
use crate::typescript::rules::support::fixes::{Edit, Fixes};
use crate::typescript::rules::support::scope::DefKind;
use crate::typescript::rules::support::view::Node;
use migration_signals::has_migration_signal;

const OPTION: &str = "index: true";
const INDEX: &str = "Index";
const BLOCKING_OPTIONS: &[&str] = &["index", "unique", "persist"];

/// The property the decorator call is written on, in a class that is a table of its own.
fn decorated_member<'v>(call: Node<'v>) -> Option<Node<'v>> {
    let decorator = call.parent().filter(|parent| parent.is("Decorator"))?;
    let member = decorator.parent().filter(|member| member.is("PropertyDefinition"))?;
    let owner = member.parent()?.parent()?;
    (!(owner.is("ClassDeclaration") && owner.flag("abstract"))).then_some(member)
}

fn is_imported(context: &Context, identifier: Node) -> bool {
    let Some((_, scopes)) = context.estree else {
        return false;
    };
    identifier.is("Identifier")
        && identifier
            .name()
            .and_then(|name| scopes.find_by_name(&name, identifier))
            .is_some_and(|symbol| {
                scopes
                    .defs(symbol)
                    .iter()
                    .all(|definition| definition.kind == DefKind::ImportBinding)
            })
}

/// The decorator before the member: on a line of its own where the member starts its line.
fn decorating(context: &Context, member: Node, callee: &str) -> Edit {
    let text = &context.file.text[..member.start() as usize];
    let before = &text[text.rfind('\n').map_or(0, |at| at + 1)..];
    Edit::insert(
        member.start(),
        if before.trim().is_empty() {
            format!("@{callee}()\n{before}")
        } else {
            format!("@{callee}() ")
        },
    )
}

fn typeorm_index(context: &Context, call: Node, member: Node) -> Option<Vec<Edit>> {
    let callee = call.node("callee")?;
    if callee.is("MemberExpression") {
        let namespace = callee.node("object").filter(|object| is_imported(context, *object))?;
        let name = format!("{}.{INDEX}", text_of(context, namespace));
        return Some(vec![decorating(context, member, &name)]);
    }
    if !is_imported(context, callee) {
        return None;
    }
    let import = Importer::of(context)?.name(&["typeorm"], INDEX, &[member])?;
    let mut edits = import.edits();
    edits.push(decorating(context, member, INDEX));
    Some(edits)
}

fn mikro_orm_index(context: &Context, call: Node) -> Option<Edit> {
    let arguments = call.nodes("arguments");
    let appended = format!("{{ {OPTION} }}");
    match arguments.as_slice() {
        [] => appending_argument(context, call, &appended),
        [.., options] if arguments.len() <= 2 && is_plain_object(Some(*options)) => {
            let blocked = options
                .nodes("properties")
                .into_iter()
                .filter_map(key_name)
                .any(|key| BLOCKING_OPTIONS.contains(&key.as_str()));
            (!blocked).then(|| adding_property(context, *options, OPTION)).flatten()
        }
        [target] if target.is("ArrowFunctionExpression") || target.is("Literal") => {
            appending_argument(context, call, &appended)
        }
        _ => None,
    }
}

pub fn index_fix(context: &Context, store: Store, call: Node) -> Fixes {
    let member = decorated_member(call).filter(|_| !has_migration_signal(context.file.path, context.file.text));
    let edits = member.and_then(|member| match store {
        Store::TypeOrm => typeorm_index(context, call, member),
        Store::MikroOrm => mikro_orm_index(context, call).map(|edit| vec![edit]),
        Store::Drizzle => None,
    });
    Fixes::suggesting("addIndex", edits)
}
