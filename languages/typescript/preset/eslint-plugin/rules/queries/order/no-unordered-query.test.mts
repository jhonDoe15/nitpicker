import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';
import { rule } from './no-unordered-query.mts';

const tester = typescriptRuleTester();
const page = (form: string) => [{ messageId: 'page', data: { form } }];
const aggregate = (form: string) => [{ messageId: 'aggregate', data: { form } }];
const KYSELY = 'import { Kysely, sql } from "kysely";';
const HELPERS = 'import { jsonArrayFrom } from "kysely/helpers/postgres";';
const KNEX = 'import knex from "knex";';
const DRIZZLE = 'import { eq } from "drizzle-orm";';
const TYPEORM = 'import { Repository } from "typeorm";';
const SEQUELIZE = 'import { Model } from "sequelize";';

tester.run('no-unordered-query', rule, {
  valid: [
    'export const m = "Select all users, then limit to 5";',
    'export const m = "Select a rate limit for this key";',
    'export const q = "select id from account where balance > :limit";',
    `${KYSELY} export const f = (db) => db.selectFrom("user").select((eb) => eb.fn.max("id").as("m")).limit(1).executeTakeFirst();`,
    `${KYSELY} export const f = (db) => db.selectFrom("a").selectAll().where((eb) => eb.exists(db.selectFrom("b").select("id").limit(1))).execute();`,
    `${KNEX} export const f = (g) => Iterator.from(g).take(5);`,
    `${DRIZZLE} export const f = (g) => g.select().limit(5);`,
    `${KYSELY} export const f = (db) => db.selectFrom("asset").selectAll().orderBy("createdAt", "desc").orderBy("id").limit(20).execute();`,
    `${KYSELY} export const f = (db, id) => db.selectFrom("user").select(sql\`1\`.as("one")).where("id", "=", id).limit(1).executeTakeFirst();`,
    `${KYSELY} export const f = (db) => db.selectFrom("user").select((eb) => eb.fn.countAll().as("n")).limit(1).executeTakeFirst();`,
    `${KYSELY} export const f = (db) => db.selectFrom("user").selectAll().executeTakeFirst();`,
    `${KYSELY} export async function f(db, sort) { let query = db.selectFrom("asset").selectAll(); if (sort) { query = query.orderBy("id"); } return query.limit(10).execute(); }`,
    `${KYSELY} export async function f(db) { const query = db.selectFrom("asset").selectAll().limit(10); return query.orderBy("id").execute(); }`,
    `${KYSELY} export async function f(db, order) { return db.selectFrom("asset").selectAll().$call(order).limit(10).execute(); }`,
    `${KYSELY} export function paged(query) { return query.limit(10); }`,
    `${KYSELY} export async function f(db) { const query = db.selectFrom("asset").selectAll().limit(10); return withOrder(query).execute(); }`,
    `${KYSELY} export const f = (db) => db.updateTable("asset").set({ a: 1 }).limit(10).execute();`,
    `${KNEX} export const f = (db) => db("users").where({ active: true }).orderBy("id").limit(20);`,
    `${KNEX} export async function f(db) { const query = db("users").limit(20); query.orderBy("id"); return query; }`,
    'export const f = (rows) => rows.slice(0, 10);',
    'export const f = (cursor) => cursor.find({}).limit(10).toArray();',
    `${TYPEORM} export const f = (repo) => repo.createQueryBuilder("u").orderBy("u.id").skip(20).take(10).getMany();`,
    `${TYPEORM} export const f = (repo) => repo.find({ where: { active: true }, order: { id: "ASC" }, take: 10 });`,
    `${DRIZZLE} export const f = (db, users) => db.select().from(users).orderBy(users.id).limit(10);`,
    'export const f = (prisma) => prisma.user.findMany({ orderBy: { id: "asc" }, take: 10, skip: 20 });',
    'export const f = (prisma) => prisma.user.findMany({ where: { active: true } });',
    'export const f = (prisma, page) => prisma.user.findMany({ ...page, take: 10 });',
    'export const f = (prisma, id) => prisma.user.findUnique({ where: { id }, include: { posts: { orderBy: { id: "asc" }, take: 5 } } });',
    'export const f = (prisma, id, name) => prisma.user.findUnique({ where: { id }, include: { posts: { [name]: true } } });',
    'export const f = (store) => store.find({ limit: 10 });',
    `${SEQUELIZE} export const f = (User) => User.findAll({ limit: 10, offset: 20, order: [["id", "ASC"]] });`,
    `${KYSELY} export const f = (db) => sql\`select * from asset order by id limit 20\`.execute(db);`,
    `${KYSELY} export const f = (db, order) => sql\`select * from asset \${sql.raw(order)} limit 20\`.execute(db);`,
    `${KYSELY} export const f = (db) => sql\`select * from asset \${sql.raw("order by id")} limit 20\`.execute(db);`,
    `${KYSELY} export const f = (db, id) => sql\`select 1 from asset where id = \${id} limit 1\`.execute(db);`,
    'export const text = "Set a limit of 20 items";',
    'export const f = (pool) => pool.query("select id from users order by id limit $1", [10]);',
    `${KYSELY} export const f = (eb) => eb.fn.jsonAgg("album").orderBy("album.name").as("albums");`,
    `${KYSELY} export const f = (eb) => sql\`coalesce(json_agg(t order by t.name), '[]')\`;`,
    `${KYSELY}${HELPERS} export const f = (eb) => jsonArrayFrom(eb.selectFrom("tag").selectAll().whereRef("tag.assetId", "=", "asset.id").orderBy("tag.value"));`,
    `${HELPERS} export const f = (eb, sub) => jsonArrayFrom(sub);`,
  ],
  invalid: [
    {
      code: `${KYSELY} export const f = (db) => db.selectFrom("asset").selectAll().limit(20).execute();`,
      errors: page('limit(20)'),
    },
    {
      code: `${KYSELY} export const f = (db, email) => db.selectFrom("user").selectAll().where("email", "=", email).limit(1).executeTakeFirst();`,
      errors: page('limit(1)'),
    },
    {
      code: `${KYSELY} export async function f(db, query) { let builder = db.selectFrom("asset").selectAll(); if (query) { builder = builder.where("name", "=", query); } return builder.offset(40).limit(20).execute(); }`,
      errors: page('offset(40)'),
    },
    {
      code: `${KNEX} export const f = (db, page) => db("users").where({ active: true }).limit(20).offset(page * 20);`,
      errors: page('limit(20)'),
    },
    {
      code: 'export const f = (knex) => knex.select("id").from("users").limit(5);',
      errors: page('limit(5)'),
    },
    {
      code: `${TYPEORM} export const f = (repo) => repo.createQueryBuilder("u").where("u.active").skip(20).take(10).getMany();`,
      errors: page('skip(20)'),
    },
    {
      code: `${DRIZZLE} export const f = (db, users) => db.select().from(users).where(eq(users.active, true)).limit(10);`,
      errors: page('limit(10)'),
    },
    {
      code: 'export const f = (prisma) => prisma.user.findMany({ where: { active: true }, take: 10 });',
      errors: page('take: 10'),
    },
    {
      code: 'export const f = (prisma, after) => prisma.user.findMany({ cursor: { id: after } });',
      errors: page('cursor: { id: after }'),
    },
    {
      code: 'export const f = (prisma, id) => prisma.user.findUnique({ where: { id }, include: { posts: { take: 5 } } });',
      errors: page('take: 5'),
    },
    {
      code: 'export const f = (db) => db.query.users.findMany({ limit: 10, with: { posts: { limit: 3 } } });',
      errors: [...page('limit: 10'), ...page('limit: 3')],
    },
    {
      code: `${TYPEORM} export const f = (repo) => repo.findAndCount({ where: { active: true }, skip: 20, take: 10 });`,
      errors: page('skip: 20'),
    },
    {
      code: `${SEQUELIZE} export const f = (User) => User.findAll({ where: { active: true }, limit: 10 });`,
      errors: page('limit: 10'),
    },
    {
      code: `${KYSELY} export const f = (db, n) => sql\`select * from asset where owner = \${n} limit 20\`.execute(db);`,
      errors: page('LIMIT 20'),
    },
    {
      code: 'export const f = (pool) => pool.query("select id from users limit $1", [10]);',
      errors: page('LIMIT $1'),
    },
    {
      code: 'export const QUERY = `SELECT id, name FROM place WHERE name ILIKE $1 OFFSET 10`;',
      errors: page('OFFSET 10'),
    },
    {
      code: `${KYSELY} export const f = (eb) => sql\`coalesce(json_agg(t), '[]')\`;`,
      errors: aggregate('json_agg(...)'),
    },
    {
      code: 'export const f = (pool) => pool.query("select a.id, array_agg(t.name) from a join t on t.a = a.id group by a.id");',
      errors: aggregate('array_agg(...)'),
    },
    {
      code: `${KYSELY} export const f = (eb) => eb.fn.jsonAgg("album").as("albums");`,
      errors: aggregate('jsonAgg("album")'),
    },
    {
      code: `${KYSELY} export const f = (eb) => eb.fn.agg("array_agg", ["tag.value"]).as("tags");`,
      errors: aggregate('agg("array_agg", ["tag.value"])'),
    },
    {
      code: `${KYSELY}${HELPERS} export const f = (eb) => jsonArrayFrom(eb.selectFrom("tag").selectAll().whereRef("tag.assetId", "=", "asset.id"));`,
      errors: aggregate('jsonArrayFrom(...)'),
    },
  ],
});

const BUILDER = (name: string) =>
  `export declare class ${name} { with(name: string): ${name}; limit(count: number): ${name}; }`;
const { tester: typedTester, typed } = typedIoProject(
  'unordered-query',
  'export {};',
  {},
  { kysely: BUILDER('Kysely'), 'drizzle-orm': BUILDER('PgDatabase'), plain: BUILDER('Plain') },
);
const pagedOn = (library: string, type: string) => ({
  ...typed(
    `import { ${type} } from "${library}"; export const f = (db: ${type}) => db.with("a").limit(10);`,
  ),
  errors: page('limit(10)'),
});

typedTester.run('no-unordered-query with types', rule, {
  valid: [
    typed('import { Plain } from "plain"; export const f = (db: Plain) => db.with("a").limit(10);'),
    typed('export const f = (db: { with(name: string): number }) => db.with("a");'),
  ],
  invalid: [pagedOn('kysely', 'Kysely'), pagedOn('drizzle-orm', 'PgDatabase')],
});

const TAGGED = 'export const f = (db, client, obj, key) =>';

tester.run('no-unordered-query SQL tags and chain shapes', rule, {
  valid: [
    `${TAGGED} html\`select * from a limit 1\`;`,
    `${TAGGED} sql\`select '\\u' from a order by id limit 5\`;`,
    `${TAGGED} getTag()\`select * from a limit 1\`;`,
    `${TAGGED} client.gql\`select * from a limit 1\`;`,
    `${TAGGED} obj[key]\`select * from a limit 1\`;`,
    `${KYSELY} export const f = (db) => { let query = db.selectFrom("a").limit(1); query++; return query; };`,
    `${HELPERS} export const f = () => jsonArrayFrom();`,
    `${TAGGED} sql\`select * from \${sql\`\${sql\`\${sql\`\${sql\`\${sql\`a\`}\`}\`}\`}\`} order by id limit 5\`;`,
  ],
  invalid: [
    {
      code: `${TAGGED} \`page: \${"select * from a limit 1"}\`;`,
      errors: page('LIMIT 1'),
    },
    {
      code: `${KYSELY} export const f = (db) => { const query = db.selectFrom("a").limit(1); query.compiled; return query.execute; };`,
      errors: page('limit(1)'),
    },
    {
      code: `${TAGGED} db.$queryRaw\`select * from a limit 1\`;`,
      errors: page('LIMIT 1'),
    },
    {
      code: `${TAGGED} client.sql\`select * from a limit 1\`;`,
      errors: page('LIMIT 1'),
    },
    {
      code: `${TAGGED} sql\`select * from (\${sql\`select * from a\`}) as x limit 5\`;`,
      errors: page('LIMIT 5'),
    },
    {
      code: `${TAGGED} sql\`select * from (select * from a limit 5) as x limit 5\`;`,
      errors: page('LIMIT 5'),
    },
    {
      code: `${KYSELY} export const f = (db) => db.selectFrom("asset").selectAll().limit(\n20).execute();`,
      errors: page('limit(20)'),
    },
    {
      code: `${KYSELY} export const f = (db, pageSize) => db.selectFrom("asset").selectAll().limit(Math.min(pageSize,\n100)).execute();`,
      errors: page('limit(...)'),
    },
    {
      code: 'export const f = (prisma) => prisma.user.findMany({ include: { a: { include: { b: { include: { c: { include: { d: { include: { e: true } } }, take: 5 } } } } } } });',
      errors: 1,
    },
  ],
});

tester.run('no-unordered-query computed option keys', rule, {
  valid: [
    'export const f = (prisma, key) => prisma.user.findMany({ [key + 1]: 1, take: 5, orderBy: { id: "asc" } });',
  ],
  invalid: [],
});

typedTester.run('no-unordered-query handles named only by a type alias', rule, {
  valid: [],
  invalid: [
    {
      ...typed(
        'type Kysely = { from(table: string): Kysely } & { limit(count: number): Kysely }; export const f = (db: Kysely) => db.from("a").limit(5);',
      ),
      errors: page('limit(5)'),
    },
  ],
});

const inFunction = (code: string) => `${KYSELY} export const f = (db, sort) => { ${code} };`;

tester.run('no-unordered-query: other names for the database', rule, {
  valid: [
    inFunction(
      'const reader = db; return reader.selectFrom("asset").orderBy("id").limit(10).execute();',
    ),
    inFunction(
      'const reader = db; let query = reader.selectFrom("asset").limit(10); if (sort) { query = query.orderBy("id"); } return query.execute();',
    ),
    inFunction('const query = sort; return query.limit(10);'),
  ],
  invalid: [
    inFunction(
      'const reader = db; return reader.selectFrom("asset").selectAll().limit(10).execute();',
    ),
    inFunction(
      'const reader = db; use(reader); await reader.selectFrom("a").orderBy("id").execute(); return reader.selectFrom("asset").limit(10).execute();',
    ),
    inFunction('const reader = db; return reader.withSchema("s").selectFrom("asset").limit(10);'),
    inFunction('const reader = db; use(reader.selectFrom("asset").limit(10).compile);'),
    inFunction('const reader = new Kysely(sort); return reader.selectFrom("asset").limit(10);'),
  ].map((code) => ({ code, errors: page('limit(10)') })),
});

tester.run('no-unordered-query: steps behind type assertions', rule, {
  valid: [
    inFunction('return db.selectFrom("a").limit!(1).orderBy("id");'),
    inFunction('return db.selectFrom("a").limit(1).orderBy!("id");'),
    inFunction('return db.selectFrom("a").limit(1)!.orderBy("id");'),
    inFunction('const query = db.selectFrom("a").limit(1)!; query.orderBy("id"); return query;'),
  ],
  invalid: [
    inFunction('return db.selectFrom("a").selectAll().limit!(1);'),
    inFunction('return db.selectFrom("a").selectAll().limit!(1).execute();'),
  ].map((code) => ({ code, errors: page('limit(1)') })),
});

tester.run('no-unordered-query: SQL with an escape JavaScript does not know', rule, {
  valid: [`${TAGGED} sql\`select name from a where name ~ '\\xZ' order by id limit 10\`;`],
  invalid: [
    {
      code: `${TAGGED} sql\`select name from a where name ~ '\\xZ' limit 10\`;`,
      errors: page('LIMIT 10'),
    },
  ],
});
