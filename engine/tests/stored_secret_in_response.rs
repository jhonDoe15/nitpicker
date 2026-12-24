//! What `stored-secret-in-response` reports and leaves alone. `« »` in a case marks the expression it reports; a case
//! without marks is silent. The rule reads one project at a time, so every case is a project of its own.
mod stored_secret;

use serde_json::Value;
use stored_secret::{assert_cases, only};

macro_rules! cases {
    ($name:ident, $file:literal) => {
        #[test]
        fn $name() {
            assert_cases(
                stringify!($name),
                include_str!(concat!("stored_secret/", $file, ".txt")),
            );
        }
    };
}

cases!(the_answer_of_every_framework_counts, "reported/frameworks");
cases!(
    tokens_sessions_cookies_and_sockets_reach_the_client_too,
    "reported/channels"
);
cases!(the_columns_come_from_the_schema_the_query_or_the_code, "reported/rows");
cases!(the_row_is_followed_from_the_query_to_the_answer, "reported/paths");
cases!(ways_to_hide_a_column_that_do_not_work_change_nothing, "reported/failed");

cases!(a_query_that_leaves_the_secret_out_is_silent, "silent/queries");
cases!(a_secret_removed_before_the_answer_is_silent, "silent/removed");
cases!(
    a_secret_removed_while_the_answer_is_written_is_silent,
    "silent/serialised"
);
cases!(a_column_that_is_no_secret_of_the_user_is_silent, "silent/other-columns");
cases!(a_row_that_never_reaches_the_client_is_silent, "silent/not-sent");
cases!(code_that_does_not_show_enough_is_silent, "silent/unclear");

cases!(
    right_and_wrong_routes_of_an_express_app_are_told_apart,
    "mixed/express-app"
);
cases!(right_and_wrong_answers_of_a_next_app_are_told_apart, "mixed/next-app");
cases!(right_and_wrong_handlers_of_a_nest_app_are_told_apart, "mixed/nest-app");

const PRISMA: &str = "--- prisma/schema.prisma < user.prisma\n";

fn message(finding: &Value) -> &str {
    finding["message"].as_str().expect("message")
}

/// The message for one route over the user of one ORM.
fn said(group: &str, model: &str, route: &str) -> String {
    message(&only(group, &format!("{model}--- src/users.ts\n{route}\n"))).to_string()
}

#[test]
fn the_message_names_the_columns_and_the_query_and_says_what_to_do() {
    let one = "import { prisma } from './db';
export async function show(req, res) {
  const user = await prisma.user.findUnique({ where: { id: req.params.id }, omit: { resetToken: true } });
  res.json(user);
}";
    let expected = "`password` of `User` is sent to the client: `prisma.user.findUnique` returns it and nothing \
                    removes it before the answer, so everyone who can call this can read it. Leave it out of the query \
                    with `omit: { password: true }`, or send only the fields that the client needs.";
    assert_eq!(said("one", PRISMA, one), expected);
    let two = "import { prisma } from './db';
export const list = async (_req, res) => res.json(await prisma.user.findMany());";
    let expected = "`password` and `resetToken` of `User` are sent to the client: `prisma.user.findMany` returns them \
                    and nothing removes them before the answer, so everyone who can call this can read them. Leave \
                    them out of the query with `omit: { password: true, resetToken: true }`, or send only the fields \
                    that the client needs.";
    assert_eq!(said("two", PRISMA, two), expected);
}

#[test]
fn a_query_in_another_file_is_named_with_its_file() {
    let files = "--- src/queries.ts
import { prisma } from './db';
export const findUser = (id) => prisma.user.findUnique({ where: { id } });
--- src/routes.ts
import { findUser } from './queries';
export const show = async (req, res) => res.json(await findUser(req.params.id));
";
    let found = only("file", &format!("{PRISMA}{files}"));
    assert_eq!(found["file"], "src/routes.ts");
    assert!(
        message(&found).contains("`prisma.user.findUnique` in `src/queries.ts` returns them"),
        "{found}"
    );
}

#[test]
fn the_advice_fits_the_database_library() {
    let answer = |query: &str| {
        let imports = "import { db, repository, users, User } from './db';";
        format!("{imports}\nexport const all = async (_req, res) => res.json(await {query});")
    };
    let drizzle = "--- src/schema.ts < user.drizzle\n--- src/db.ts\nexport { users } from './schema';\n";
    let columns = said("drizzle", drizzle, &answer("db.query.users.findMany()"));
    assert!(columns.contains("`columns: { passwordHash: false }`"), "{columns}");
    let mongoose = "--- src/user.ts < user.mongoose\n--- src/db.ts\nexport { User } from './user';\n";
    let select = said("mongoose", mongoose, &answer("User.find()"));
    assert!(select.contains("`.select('-password')`"), "{select}");
    let sequelize = "--- src/user.ts < user.sequelize\n--- src/db.ts\nexport { User } from './user';\n";
    let attributes = said("sequelize", sequelize, &answer("User.findAll()"));
    assert!(
        attributes.contains("`attributes: { exclude: ['password'] }`"),
        "{attributes}"
    );
    let typeorm = "--- src/user.ts < user.typeorm\n--- src/db.ts
import { dataSource } from './data-source';
import { User } from './user';
export const repository = dataSource.getRepository(User);
";
    let hidden = said("typeorm", typeorm, &answer("repository.find()"));
    assert!(hidden.contains("`select`"), "{hidden}");
}

#[test]
fn a_way_to_hide_the_column_that_does_not_work_is_explained() {
    let mongoose = "--- src/user.ts < user.mongoose\n";
    let deleted = "import { User } from './user';
export async function show(req, res) {
  const user = await User.findById(req.params.id);
  delete user.password;
  res.json(user);
}";
    let text = said("delete", mongoose, deleted);
    assert!(
        text.contains("`delete` removes nothing from a Mongoose document"),
        "{text}"
    );
    let entity = "--- src/user.ts
import { Exclude } from 'class-transformer';
import { Column, Entity } from 'typeorm';
@Entity()
export class User {
  @Exclude() @Column() password: string;
}
";
    let excluded = "import { dataSource } from './data-source';
import { User } from './user';
export const all = async (_req, res) => res.json(await dataSource.getRepository(User).find());";
    let text = said("exclude", entity, excluded);
    assert!(
        text.contains("`@Exclude()` has no effect without `ClassSerializerInterceptor`"),
        "{text}"
    );
}

#[test]
fn a_token_is_said_to_be_readable() {
    let route = "import jwt from 'jsonwebtoken';
import { prisma } from './db';
export async function login(_req, res) {
  const user = await prisma.user.findFirst();
  res.json({ token: jwt.sign({ user }, process.env.SECRET) });
}";
    let text = said("token", PRISMA, route);
    assert!(text.contains("everyone who holds the token can read them"), "{text}");
}

#[test]
fn a_finding_is_known_by_the_model_and_its_columns_so_that_a_renamed_variable_makes_no_new_one() {
    let of = |name: &str| {
        let query = format!("const {name} = await prisma.user.findFirst();");
        let route = format!("import {{ prisma }} from './db';\nexport async function show(_req, res) {{\n  {query}\n");
        only(
            name,
            &format!("{PRISMA}--- src/users.ts\n{route}  res.json({name});\n}}\n"),
        )
    };
    let (before, after) = (of("user"), of("person"));
    assert_eq!(before["data"]["subject"], "User.password,resetToken");
    assert_eq!(after["data"], before["data"]);
}
