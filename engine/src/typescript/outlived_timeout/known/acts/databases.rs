//! What the calls of database packages change.
use super::{Act, Kind, Power};
use crate::typescript::outlived_timeout::known::things::Lib;
use crate::typescript::outlived_timeout::world::World;
use crate::typescript::outlived_timeout::world::at::At;
use oxc_ast::AstKind;
use regex::Regex;
use std::sync::LazyLock;

const ADDING: [&str; 7] = ["increment", "decrement", "multiply", "divide", "push", "$inc", "$push"];
const LOADS: [&str; 6] = [
    "findOne",
    "findOneBy",
    "findOneOrFail",
    "findOneByOrFail",
    "find",
    "preload",
];

fn row(power: Power) -> Option<Act> {
    Act::of(power, Kind::Row)
}

/// The SQL that a call sends, with the values it is filled with left out.
pub fn sql<'w>(world: &World<'w>, call: At<'w>) -> Option<String> {
    let written = |at: At<'w>| match at.kind() {
        AstKind::TemplateLiteral(it) => Some(
            it.quasis
                .iter()
                .map(|part| part.value.raw.as_str())
                .collect::<Vec<_>>()
                .join(" ? "),
        ),
        AstKind::TaggedTemplateExpression(it) => Some(
            it.quasi
                .quasis
                .iter()
                .map(|part| part.value.raw.as_str())
                .collect::<Vec<_>>()
                .join(" ? "),
        ),
        _ => world.string(at),
    };
    if let Some(text) = written(call) {
        return Some(text);
    }
    let first = call.argument(0)?;
    let held = world
        .object(first)
        .and_then(|object| world.property(object, "text").or(world.property(object, "sql")));
    let code = match world.value(held.unwrap_or(first)) {
        crate::typescript::outlived_timeout::world::names::Value::Code(code) => code,
        _ => return None,
    };
    written(code)
}

/// `insert into notes (id, text) values ($1, $2)`: a second row with the same id is refused.
fn names_id(text: &str) -> bool {
    static NAMED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^\s*insert\s+into\s+[\w."`]+\s*\((?:[^)]*,)?\s*["`]?id["`]?\s*[,)]"#).expect("pattern")
    });
    static MADE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"uuid|nextval|random|\bdefault\b|\bselect\b").expect("pattern"));
    NAMED.is_match(text) && !MADE.is_match(text)
}

/// What a piece of SQL changes.
fn changed(text: &str, brings_fresh: bool) -> Option<Act> {
    static COMMENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/|--[^\n]*").expect("pattern"));
    static ADDS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"(?s)\bset\b.*?["`]?\b(\w+)["`]?\s*=\s*(?:\w+\.)?(?:coalesce\s*\(\s*)?["`]?(\w+)["`]?[^,=]*?[-+*|]"#,
        )
        .expect("pattern")
    });
    static WRITES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^\s*(?:with\b.*?\)\s*)?(insert|replace|update|delete|truncate|merge)\b").expect("pattern")
    });
    let text = COMMENT.replace_all(text, " ").to_ascii_lowercase().replace('\n', " ");
    let verb = WRITES.captures(&text)?;
    let harmless = [
        "on conflict",
        "on duplicate key",
        "insert ignore",
        "insert or ",
        "where not exists",
    ];
    match &verb[1] {
        "insert" if harmless.iter().any(|sign| text.contains(sign)) => row(Power::Same),
        "insert" if names_id(&text) && !brings_fresh => row(Power::Same),
        "insert" => row(Power::Once),
        "update" if ADDS.captures_iter(&text).any(|found| found[1] == found[2]) => row(Power::Once),
        _ => row(Power::Same),
    }
}

/// The whole expression that a call of a query builder belongs to.
fn chain<'w>(call: At<'w>) -> &'w str {
    let mut whole = call;
    while whole.up().member().is_some() || whole.up().callee() == Some(whole) {
        whole = whole.up();
    }
    whole.text()
}

fn prisma<'w>(world: &World<'w>, names: &[&str], call: At<'w>) -> Option<Act> {
    if let [raw] = names {
        return raw
            .starts_with("$executeRaw")
            .then(|| changed(&sql(world, call)?, world.brings_fresh(call)))
            .flatten();
    }
    let [model, method] = names else { return None };
    let data = call.argument(0);
    let shown = |name: &str| {
        data.and_then(|data| world.object(data))
            .and_then(|object| world.property(object, name))
    };
    match *method {
        "create"
            if shown("data").and_then(|data| world.object(data)).is_some_and(|data| {
                world.has_own_id(data, call)
                    || is_account(model) && world.property(data, "email").is_some()
                    || world.repeats_key(model, data, call)
            }) =>
        {
            row(Power::Same)
        }
        "createMany" | "createManyAndReturn" if shown("skipDuplicates").is_some() => row(Power::Same),
        "create" | "createMany" | "createManyAndReturn" => row(Power::Once),
        "update" | "updateMany" | "upsert" if data.is_some_and(|data| world.adds(data, &ADDING)) => row(Power::Once),
        "update" | "updateMany" | "upsert" | "delete" | "deleteMany" => row(Power::Same),
        _ => None,
    }
}

/// Tables where an address belongs to one row only.
fn is_account(model: &str) -> bool {
    matches!(
        model,
        "user" | "users" | "account" | "customer" | "member" | "subscriber" | "newsletterSubscriber"
    )
}

fn typeorm<'w>(world: &World<'w>, lib: Lib, names: &[&str], call: At<'w>) -> Option<Act> {
    let [method] = names else { return None };
    let subject = if lib == Lib::TypeormRepository {
        call.argument(0)
    } else {
        call.arguments().into_iter().next_back()
    };
    let is_loaded = |at: At<'w>| match world.value(at) {
        crate::typescript::outlived_timeout::world::names::Value::Code(code) => LOADS.contains(&code.called()),
        _ => false,
    };
    match *method {
        "save" if subject.is_some_and(is_loaded) => row(Power::Same),
        "save" | "insert" if subject.is_some_and(|row| world.has_own_id(row, call)) => row(Power::Same),
        "save" | "insert" | "increment" | "decrement" => row(Power::Once),
        "update" | "delete" | "softDelete" | "upsert" | "remove" | "softRemove" | "restore" => row(Power::Same),
        "query" => changed(&sql(world, call)?, world.brings_fresh(call)),
        _ => None,
    }
}

fn mongo<'w>(world: &World<'w>, method: &str, call: At<'w>) -> Option<Act> {
    let adds = || call.arguments().iter().any(|argument| world.adds(*argument, &ADDING));
    match method {
        "insertOne" | "create" if call.argument(0).is_some_and(|row| world.has_own_id(row, call)) => row(Power::Same),
        "insertOne" | "insertMany" | "create" => row(Power::Once),
        "updateOne" | "updateMany" | "findOneAndUpdate" | "findByIdAndUpdate" if adds() => row(Power::Once),
        "updateOne" | "updateMany" | "findOneAndUpdate" | "findByIdAndUpdate" | "replaceOne" | "deleteOne"
        | "deleteMany" | "findOneAndDelete" | "findByIdAndDelete" | "findOneAndReplace" => row(Power::Same),
        _ => None,
    }
}

fn builder<'w>(world: &World<'w>, names: &[&str], call: At<'w>) -> Option<Act> {
    let whole = chain(call);
    match names.last().copied()? {
        "insert"
            if ["onConflict", "onDuplicate", ".ignore("]
                .iter()
                .any(|sign| whole.contains(sign)) =>
        {
            row(Power::Same)
        }
        "insert" if world.is_refused_twice(call) => row(Power::Same),
        "insert" | "batchInsert" | "increment" | "decrement" => row(Power::Once),
        "update" if whole.contains("sql`") || whole.contains(".raw(") => row(Power::Once),
        "update" | "upsert" | "del" | "delete" | "truncate" => row(Power::Same),
        "execute" | "raw" | "run" => changed(
            &sql(world, call).or_else(|| sql(world, call.argument(0)?))?,
            world.brings_fresh(call),
        ),
        _ => None,
    }
}

/// What a call of a known database object changes, or none when it only reads or nothing is known.
pub fn act<'w>(world: &World<'w>, lib: Lib, names: &[&str], call: At<'w>) -> Option<Act> {
    match lib {
        Lib::Prisma | Lib::PrismaTx => prisma(world, names, call),
        Lib::PgPool | Lib::PgConnection | Lib::PgClient | Lib::MysqlPool | Lib::MysqlConnection | Lib::MysqlClient => {
            matches!(names, ["query" | "execute"])
                .then(|| changed(&sql(world, call)?, world.brings_fresh(call)))
                .flatten()
        }
        Lib::TypeormManager | Lib::TypeormRepository | Lib::TypeormRunner | Lib::TypeormSource => {
            typeorm(world, lib, names, call)
        }
        Lib::Drizzle | Lib::DrizzleTx if names.len() == 1 => builder(world, names, call),
        Lib::Knex | Lib::KnexTx => builder(world, names, call),
        Lib::Supabase => names.contains(&"from").then(|| builder(world, names, call)).flatten(),
        Lib::MongoCollection | Lib::MongooseModel => mongo(world, names.last()?, call),
        _ => None,
    }
}
