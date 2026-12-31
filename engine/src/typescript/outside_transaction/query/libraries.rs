use super::lists::{
    BUILDER_ENDS, DRIZZLE_STARTS, KNEX_OTHER, KNEX_WRITES, KYSELY_ENDS, KYSELY_STARTS, PRISMA_READS, PRISMA_WRITES,
    SEQUELIZE_READS, SEQUELIZE_WRITES, TYPEORM_READS, TYPEORM_WRITES,
};
use super::{Query, tables};
use crate::typescript::outside_transaction::chain::Link;
use crate::typescript::outside_transaction::things::{self, Thing};
use oxc_ast::ast::{Argument, CallExpression, Expression};

fn first_argument<'a>(call: &'a CallExpression<'a>) -> Option<&'a Expression<'a>> {
    call.arguments.first().and_then(Argument::as_expression)
}

fn named(expression: Option<&Expression>) -> String {
    let found = expression.and_then(things::packages::text_of);
    found.unwrap_or_default().to_string()
}

fn raw(text: &str, link: usize, call: &CallExpression) -> Option<Query> {
    let given = call.arguments.first().and_then(Argument::as_expression);
    let sql = given.map_or_else(String::new, |given| tables::sql_of(given, text));
    let (writes, table) = tables::read_sql(&sql)?;
    Some(Query { writes, table, link })
}

fn first_call(links: &[Link]) -> Option<usize> {
    links
        .iter()
        .position(|link| link.call.is_some() || link.tagged.is_some())
}

pub fn prisma(text: &str, links: &[Link]) -> Option<Query> {
    let link = first_call(links)?;
    let method = links[link].name;
    let writes = PRISMA_WRITES.contains(&method);
    if !writes && !PRISMA_READS.contains(&method) {
        return None;
    }
    let table = if let Some(tagged) = links[link].tagged {
        let span = tagged.quasi.span;
        let sql = &text[span.start as usize..span.end as usize];
        tables::read_sql(sql)?.1
    } else if method.starts_with('$') {
        let given = links[link].call.and_then(first_argument);
        let sql = given.map_or_else(String::new, |given| tables::sql_of(given, text));
        tables::read_sql(&sql)?.1
    } else {
        link.checked_sub(1)
            .map_or_else(String::new, |before| links[before].name.to_string())
    };
    Some(Query { writes, table, link })
}

fn argument_of_link(links: &[Link], name: &str) -> String {
    let found = links.iter().find(|link| link.name == name);
    named(found.and_then(|link| link.call).and_then(first_argument))
}

pub fn drizzle(text: &str, links: &[Link]) -> Option<Query> {
    let start = links.iter().position(|link| link.call.is_some())?;
    let first = &links[start];
    if links.first().is_some_and(|link| link.name == "query") {
        let many = matches!(first.name, "findMany" | "findFirst");
        let table = links.get(1).map_or_else(String::new, |link| link.name.to_string());
        return many.then_some(Query {
            writes: false,
            table,
            link: start,
        });
    }
    let found = |writes, table| {
        Some(Query {
            writes,
            table,
            link: start,
        })
    };
    match first.name {
        "with" => {
            let inner = links.iter().position(|link| DRIZZLE_STARTS.contains(&link.name))?;
            let writes = matches!(links[inner].name, "insert" | "update" | "delete");
            found(writes, String::new())
        }
        "$count" => found(false, named(first.call.and_then(first_argument))),
        "execute" | "run" | "all" | "get" => raw(text, start, first.call?),
        name if DRIZZLE_STARTS.contains(&name) => match name {
            "insert" | "update" | "delete" => found(true, named(first.call.and_then(first_argument))),
            _ => found(false, argument_of_link(links, "from")),
        },
        _ => None,
    }
}

fn entity_of(thing: &Thing, call: &CallExpression) -> String {
    if let Thing::Repository(_, entity) | Thing::Record(entity) = thing {
        return entity.clone();
    }
    let given = first_argument(call);
    let class = matches!(given, Some(Expression::Identifier(id)) if id.name.starts_with(char::is_uppercase));
    if class { named(given) } else { String::new() }
}

fn builder(links: &[Link], table: String, link: usize) -> Option<Query> {
    let ends = links.iter().any(|one| BUILDER_ENDS.contains(&one.name));
    let writes = links
        .iter()
        .any(|one| matches!(one.name, "update" | "delete" | "insert" | "softDelete"));
    ends.then_some(Query { writes, table, link })
}

pub fn typeorm(text: &str, thing: &Thing, links: &[Link]) -> Option<Query> {
    let link = first_call(links)?;
    let method = links[link].name;
    let call = links[link].call?;
    if method == "query" {
        return raw(text, link, call);
    }
    let table = entity_of(thing, call);
    if method == "createQueryBuilder" {
        return builder(links, table, link);
    }
    let writes = TYPEORM_WRITES.contains(&method);
    (writes || TYPEORM_READS.contains(&method)).then_some(Query { writes, table, link })
}

pub fn sequelize(text: &str, thing: &Thing, links: &[Link]) -> Option<Query> {
    let link = first_call(links)?;
    let method = links[link].name;
    let table = match thing {
        Thing::Model(name) | Thing::Row(name) => name.clone(),
        _ if method == "query" => return raw(text, link, links[link].call?),
        _ => return None,
    };
    let writes = SEQUELIZE_WRITES.contains(&method);
    (writes || SEQUELIZE_READS.contains(&method)).then_some(Query { writes, table, link })
}

pub fn knex(text: &str, links: &[Link]) -> Option<Query> {
    if links.iter().any(|link| KNEX_OTHER.contains(&link.name)) {
        return None;
    }
    let link = first_call(links)?;
    if links[link].name == "raw" {
        return raw(text, link, links[link].call?);
    }
    let writes = links.iter().any(|one| KNEX_WRITES.contains(&one.name));
    let mut table = String::new();
    for one in links {
        if matches!(one.name, "" | "from" | "into" | "table" | "batchInsert") {
            table = named(one.call.and_then(first_argument));
            break;
        }
    }
    Some(Query { writes, table, link })
}

pub fn kysely(links: &[Link]) -> Option<Query> {
    let link = first_call(links)?;
    let first = &links[link];
    if !KYSELY_STARTS.contains(&first.name) || !links.iter().any(|one| KYSELY_ENDS.contains(&one.name)) {
        return None;
    }
    let writes = links.iter().any(|one| {
        matches!(
            one.name,
            "insertInto" | "updateTable" | "deleteFrom" | "replaceInto" | "mergeInto"
        )
    });
    Some(Query {
        writes,
        table: named(first.call.and_then(first_argument)),
        link,
    })
}
