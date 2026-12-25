//! Statements that change a stored record, and how they pick it: Prisma, Drizzle, Kysely, Mongoose, Supabase
//! and Firestore.
use super::super::names::is_privileged;
use super::filters::{argument, compared, member, only_counts, picked};
use super::given::Given;
use super::sql::sent;
use super::{Code, Mention, called};
use oxc_ast::AstKind;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_semantic::NodeId;
use oxc_span::{GetSpan, Span};

#[derive(Debug)]
pub struct Write {
    /// Changes or deletes an existing record that the caller names by its id.
    pub picked: bool,
    pub deletes: bool,
    /// The client acts as the signed-in user unless what built it says otherwise.
    pub client: Option<Mention>,
}

/// The client is made with the service key in this module.
fn holds_service_key<'b>(code: &Code<'b>, root: Option<&'b Expression<'b>>) -> bool {
    let init = match root {
        Some(Expression::Identifier(name)) => code.initializer(name),
        other => other,
    };
    init.is_some_and(|init| {
        let span = init.span();
        super::is_service_key(&code.parsed.text[span.start as usize..span.end as usize])
    })
}

struct Link<'b> {
    name: &'b str,
    call: Option<&'b CallExpression<'b>>,
}

/// The calls and members of a chain, last one first, and what it starts from.
fn chain<'b>(call: &'b CallExpression<'b>) -> (Vec<Link<'b>>, Option<&'b Expression<'b>>) {
    let (mut links, mut callee, mut pending) = (Vec::new(), call.callee.get_inner_expression(), Some(call));
    loop {
        match callee {
            Expression::StaticMemberExpression(member) => {
                links.push(Link {
                    name: member.property.name.as_str(),
                    call: pending.take(),
                });
                callee = member.object.get_inner_expression();
            }
            Expression::ComputedMemberExpression(member) => {
                links.push(Link {
                    name: "",
                    call: pending.take(),
                });
                callee = member.object.get_inner_expression();
            }
            Expression::CallExpression(inner) => {
                if pending.is_some() {
                    return (links, None);
                }
                pending = Some(inner);
                callee = inner.callee.get_inner_expression();
            }
            Expression::AwaitExpression(waited) => callee = waited.argument.get_inner_expression(),
            root => return (links, Some(root)),
        }
    }
}

fn is_delete(name: &str) -> bool {
    name.contains("elete") || name.contains("emove")
}

/// The function or object that a Supabase client comes from.
fn client<'b>(code: &Code<'b>, root: Option<&'b Expression<'b>>) -> Mention {
    let from = match root {
        Some(Expression::Identifier(name)) => match code.initializer(name).map(Expression::get_inner_expression) {
            Some(Expression::AwaitExpression(waited)) => Some(waited.argument.get_inner_expression()),
            Some(init) => Some(init),
            None => root,
        },
        _ => root,
    };
    let from = match from {
        Some(Expression::CallExpression(call)) => Some(call.callee.get_inner_expression()),
        other => other,
    };
    let name = from.and_then(called).unwrap_or_default().to_string();
    Mention {
        name,
        member: None,
        is_called: true,
    }
}

const PRISMA: [&str; 5] = ["update", "delete", "updateMany", "deleteMany", "upsert"];
const MONGOOSE_ID: [&str; 4] = [
    "findByIdAndUpdate",
    "findByIdAndDelete",
    "findByIdAndRemove",
    "findByIdAndReplace",
];
const MONGOOSE: [&str; 8] = [
    "findOneAndUpdate",
    "findOneAndDelete",
    "findOneAndReplace",
    "findOneAndRemove",
    "updateOne",
    "deleteOne",
    "updateMany",
    "deleteMany",
];
pub const CREATES: [&str; 6] = [
    "create",
    "createMany",
    "insertOne",
    "insertMany",
    "insertInto",
    "insert",
];

/// The change a whole chain of calls makes; the calls inside it are not looked at on their own.
pub fn of_call<'b>(code: &Code<'b>, given: &Given, id: NodeId, call: &'b CallExpression<'b>) -> Option<Write> {
    if let AstKind::StaticMemberExpression(member) = code.above(id)
        && member.object.span().contains_inclusive(call.span)
    {
        return None;
    }
    let (links, root) = chain(call);
    let write = |filters: Vec<(String, Span)>, payload, name: &str| {
        let picked = picked(given, &filters) && !only_counts(code, payload);
        Some(Write {
            picked,
            deletes: is_delete(name),
            client: None,
        })
    };
    let called = |names: &[&str]| {
        links
            .iter()
            .find_map(|link| Some((link.name, link.call?)).filter(|(name, _)| names.contains(name)))
    };
    let filters = |value: Option<&'b Expression<'b>>| {
        let mut found = Vec::new();
        value
            .into_iter()
            .for_each(|value| compared(code, value, "", &mut found, 0));
        found
    };
    if let Some((_, table)) = called(&["from"])
        && let Some((name, change)) = called(&["update", "delete", "upsert", "insert"])
        && table.arguments.len() == 1
        && change
            .arguments
            .first()
            .is_none_or(|first| !matches!(first.as_expression(), Some(Expression::Identifier(_))) || name != "delete")
    {
        let mut found = Vec::new();
        for link in &links {
            let Some(call) = link.call else { continue };
            match link.name {
                "eq" | "in" => {
                    if let (Some(Expression::StringLiteral(column)), Some(value)) =
                        (argument(call, 0), argument(call, 1))
                    {
                        found.push((column.value.as_str().unwrap_or_default().to_string(), value.span()));
                    }
                }
                "match" => found.extend(filters(argument(call, 0))),
                _ => {}
            }
        }
        let client = client(code, root);
        let own = is_privileged(&client.name) || holds_service_key(code, root);
        let made = write(found, argument(change, 0), name)?;
        return Some(Write {
            client: (!own).then_some(client),
            ..made
        });
    }
    if let Some((_, document)) = called(&["doc"])
        && called(&["collection"]).is_some()
        && let Some((name, change)) = called(&["update", "delete", "set"])
    {
        let filters = argument(document, 0)
            .map(|value| ("id".to_string(), value.span()))
            .into_iter()
            .collect();
        return write(filters, argument(change, 0), name);
    }
    if let Some((name, change)) = called(&MONGOOSE_ID) {
        let filters = argument(change, 0)
            .map(|value| ("id".to_string(), value.span()))
            .into_iter()
            .collect();
        return write(filters, argument(change, 1), name);
    }
    if let Some((name, change)) = called(&PRISMA)
        && let Some(options) = argument(change, 0)
        && let Some(filter) = member(code, options, "where")
        && links.len() > 1
    {
        return write(filters(Some(filter)), member(code, options, "data"), name);
    }
    if let Some((name, change)) = called(&MONGOOSE) {
        return write(filters(argument(change, 0)), argument(change, 1), name);
    }
    if let Some((_, filter)) = called(&["where"])
        && let Some((name, _)) = called(&["update", "delete", "updateTable", "deleteFrom"])
    {
        let set = called(&["set"]).and_then(|(_, set)| argument(set, 0));
        if let (Some(Expression::StringLiteral(column)), Some(value)) = (argument(filter, 0), argument(filter, 2)) {
            return write(
                vec![(column.value.as_str().unwrap_or_default().to_string(), value.span())],
                set,
                name,
            );
        }
        return write(filters(argument(filter, 0)), set, name);
    }
    if let Some((name, change)) = called(&["query", "execute", "$executeRawUnsafe", "run", "prepare"])
        && let Some(sql) = argument(change, 0)
    {
        return sent(given, name, sql, change);
    }
    let created = called(&CREATES).is_some_and(|(_, call)| !call.arguments.is_empty()) && links.len() > 1;
    created.then_some(Write {
        picked: false,
        deletes: false,
        client: None,
    })
}
