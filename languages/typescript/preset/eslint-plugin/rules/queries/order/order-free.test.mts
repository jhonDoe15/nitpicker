import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-unordered-query.mts';

const DRIZZLE = `import { and, eq, inArray, not, notInArray } from 'drizzle-orm';
import { db, messages, sessions, users } from './db.ts';`;
const KNEX = "import knex from 'knex';";
const KYSELY = "import { Kysely } from 'kysely';";
const TYPEORM = "import { In, Repository } from 'typeorm';";
const MONGOOSE = "import mongoose, { model } from 'mongoose';";
const page = (form: string) => [{ messageId: 'page', data: { form } }];
const drizzle = (body: string) => `${DRIZZLE}\nexport async function f(id, n) { ${body} }`;
const knex = (body: string) => `${KNEX}\nexport async function f(db, id, n) { ${body} }`;
const kysely = (body: string) => `${KYSELY}\nexport async function f(db, id, n) { ${body} }`;
const typeorm = (body: string) => `${TYPEORM}\nexport async function f(repo, id, n) { ${body} }`;
const prisma = (body: string) => `export async function f(prisma, id, n) { ${body} }`;
const invalid = (form: string, codes: readonly string[]) =>
  codes.map((code) => ({ code, errors: page(form) }));

const seats = (filter: string) => `import { and, eq } from 'drizzle-orm';
import { pgTable, primaryKey, text } from 'drizzle-orm/pg-core';
const seats = pgTable('seats', { code: text('code'), org: text('org') }, (t) => [primaryKey({ columns: [t.code, t.org] })]);
export async function f(db, id, n) { return db.select().from(seats).where(${filter}).limit(2); }`;

const OF_USER = 'db.select().from(sessions).where(eq(sessions.userId, id))';

typescriptRuleTester().run('no-unordered-query: rows that are only counted', rule, {
  valid: [
    drizzle(`const [row] = await ${OF_USER}.limit(1); return row === undefined;`),
    drizzle(`const [row] = await ${OF_USER}.limit(1); if (!row) throw new Error('none');`),
    drizzle(`const [row] = await ${OF_USER}.limit(1); return Boolean(row) && n > 1;`),
    drizzle(`const rows = await ${OF_USER}.limit(1); return rows[0] != null;`),
    drizzle(`const rows = await ${OF_USER}.limit(1); return rows.at(0) !== undefined;`),
    drizzle(`const rows = await ${OF_USER}.limit(n + 1); const last = rows[n]; return !!last;`),
    drizzle(`const { length } = await ${OF_USER}.limit(n); return length;`),
    drizzle(`return (await ${OF_USER}.limit(n)).length;`),
    drizzle(`return ${OF_USER}.limit(n).then((rows) => rows.length);`),
    drizzle(`const rows = ${OF_USER}.limit(n).all(); return rows.length > 2;`),
    drizzle(
      `const [rows, [first]] = await Promise.all([${OF_USER}.limit(n), ${OF_USER}.limit(1)]); return rows.length > 2 || first !== undefined;`,
    ),
    typeorm(
      'const query = repo.createQueryBuilder("u").where("u.active").take(1); const row = await query.getOne(); return row !== null;',
    ),
    prisma(
      'const rows = await prisma.user.findMany({ where: { active: true }, take: n }); return rows.length === n;',
    ),
    'export async function f(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 1", [id]); return rows.length > 0; }',
    'export async function f(pool, id) { const found = await pool.query("select id from a where b = $1 limit 1", [id]); return found.rowCount > 0 && found.rows[0] !== undefined; }',
    'export async function f(prisma, id) { const rows = await prisma.$queryRaw`select id from a where b = ${id} limit 1`; return rows.length > 0; }',
  ],
  invalid: [
    ...invalid('limit(1)', [
      drizzle(`const [row] = await ${OF_USER}.limit(1); return row;`),
      drizzle(`const [row] = await ${OF_USER}.limit(1); return row ?? undefined;`),
      drizzle(`const [row] = await ${OF_USER}.limit(1); return row === n;`),
      drizzle(`const [row = {}] = await ${OF_USER}.limit(1); return row === undefined;`),
      drizzle(`const [, ...rest] = await ${OF_USER}.limit(1); return rest.length;`),
      drizzle(`let rows = await ${OF_USER}.limit(1); rows = [...rows, n]; return rows.length;`),
      drizzle(`const { length, 0: row } = await ${OF_USER}.limit(1); return length > 0 && row;`),
      drizzle(`const rows = await ${OF_USER}.limit(1);`),
      drizzle(
        `const rows = await ${OF_USER}.limit(1); return rows.filter((row) => row.on).length;`,
      ),
      drizzle(`const rows = await ${OF_USER}.limit(1); rows.length = 0; return rows.length;`),
      drizzle(`const rows = await ${OF_USER}.limit(1); return n && rows;`),
      drizzle(`return ${OF_USER}.limit(1).then((rows) => rows[0]);`),
      drizzle(`return ${OF_USER}.limit(1).then(first);`),
      drizzle(`const [rows] = await Promise.all([${OF_USER}.limit(1)]); return rows[0];`),
      drizzle(`const [rows] = await Promise.race([${OF_USER}.limit(1)]); return rows.length;`),
      kysely(
        'const row = await db.selectFrom("file").selectAll().where("n", "=", n).limit(1).executeTakeFirst(); return row.length;',
      ),
    ]),
    ...invalid('offset(n)', [
      drizzle(`const rows = await ${OF_USER}.offset(n).limit(1); return rows.length > 0;`),
    ]),
    ...invalid('take: n', [
      typeorm(
        'const [rows, total] = await repo.findAndCount({ where: { active: true }, take: n }); return rows.length < total;',
      ),
    ]),
    ...invalid('LIMIT 1', [
      'export async function f(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 1", [id]); return rows[0]; }',
      'export async function f(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 1 offset 3", [id]); return rows.length; }',
      'export async function f(pool, id) { const { rows } = await pool.query("select a.id from a join (select id from b limit 1) c on c.id = a.id", [id]); return rows.length; }',
    ]),
  ],
});

typescriptRuleTester().run('no-unordered-query: one id', rule, {
  valid: [
    drizzle('return db.select().from(sessions).where(eq(id, sessions.id)).limit(1);'),
    drizzle('return db.select().from(sessions).where(eq(sessions.id, id)).limit(2);'),
    seats('and(eq(seats.org, id), eq(seats.code, n))'),
    drizzle(
      'return db.select().from(sessions).innerJoin(users, eq(sessions.userId, users.id)).where(eq(sessions.id, id)).limit(1);',
    ),
    knex('return db("users").where("id", id).limit(1);'),
    knex('return db("users").where("users.id", "=", id).andWhere({ active: true }).limit(1);'),
    knex('return db("users as u").where({ "u.id": id }).limit(1);'),
    knex(
      'return db("posts").join("users", "users.id", "posts.user_id").where("posts.id", id).limit(1);',
    ),
    kysely(
      'return db.selectFrom("user as u").selectAll().where("u.id", "=", id).limit(1).execute();',
    ),
    kysely(
      'return db.selectFrom("user").selectAll().where((eb) => eb.and([eb("on", "=", true), eb("id", "=", id)])).limit(1).execute();',
    ),
    kysely(
      'return db.selectFrom("user").selectAll().where((eb) => { return eb("id", "=", id); }).limit(1).execute();',
    ),
    typeorm(
      'return repo.createQueryBuilder("u").where("u.id = :id AND u.on = :on", { id }).limit(1).getOne();',
    ),
    typeorm('return repo.find({ where: { id }, take: 1 });'),
    prisma('return prisma.user.findMany({ where: { id: { equals: id } }, take: 1 });'),
    prisma('return prisma.user.findMany({ where: { AND: [{ on: true }, { id }] }, take: 1 });'),
    prisma('return prisma.user.findMany({ where: { ...n, id }, take: 1 });'),
    'export const f = (pool, id) => pool.query("select * from users u where u.id = $1 and u.on = true limit 1", [id]);',
    `export const f = (pool, id) => pool.query('select * from users where "id" = $1 limit 1', [id]);`,
  ],
  invalid: [
    ...invalid('limit(2)', [
      seats('eq(seats.org, id)'),
      drizzle('return db.select().from(sessions).where(eq(sessions.userId, id)).limit(2);'),
    ]),
    ...invalid('limit(1)', [
      drizzle('return db.select().from(sessions).where(not(eq(sessions.id, id))).limit(1);'),
      drizzle(
        'return db.select().from(sessions).where(eq(sessions.id, sessions.parentId)).limit(1);',
      ),
      drizzle(
        'return db.select().from(sessions).innerJoin(messages, eq(messages.sessionId, sessions.id)).where(eq(sessions.id, id)).limit(1);',
      ),
      drizzle(
        'return db.select().from(sessions).innerJoin(users, eq(sessions.userId, users.id)).where(eq(users.id, id)).limit(1);',
      ),
      drizzle(
        'return db.select().from(sessions).where(n ? eq(sessions.id, id) : undefined).limit(1);',
      ),
      knex('return db("users").where("id", ">", id).limit(1);'),
      knex('return db("users").where("user_id", id).limit(1);'),
      knex('return db("users").where("id", [id, n]).limit(1);'),
      knex('return db("users").where("id", id).orWhere("parent", id).limit(1);'),
      knex('return db("users").where("id", db.ref("parent")).limit(1);'),
      typeorm(
        'return repo.createQueryBuilder("u").where("u.id = :id OR u.on = :on", { id }).limit(1).getOne();',
      ),
      kysely(
        'return db.selectFrom("user").selectAll().where((eb) => eb.or([eb("on", "=", true), eb("id", "=", id)])).limit(1).execute();',
      ),
      kysely(
        'return db.selectFrom("user").selectAll().where((eb) => { log(id); return eb("id", "=", id); }).limit(1).execute();',
      ),
    ]),
    ...invalid('take: 1', [
      typeorm('return repo.find({ where: { id: In(id) }, take: 1 });'),
      typeorm('return repo.find({ where: [{ id }, { parent: id }], take: 1 });'),
      prisma('return prisma.user.findMany({ where: { id: { in: id } }, take: 1 });'),
      prisma('return prisma.user.findMany({ where: { id, ...n }, take: 1 });'),
      prisma('return prisma.user.findMany({ where: { OR: [{ id }, { on: true }] }, take: 1 });'),
    ]),
    ...invalid('LIMIT 1', [
      'export const f = (pool, id) => pool.query("select * from users where id = $1 or parent = $1 limit 1", [id]);',
      'export const f = (pool, id) => pool.query("select * from users u join posts p on p.user_id = u.id where u.id = $1 limit 1", [id]);',
      'export const f = (pool, id) => pool.query("select * from users where user_id = $1 limit 1", [id]);',
    ]),
  ],
});

const EXPIRED =
  'db.select({ id: sessions.id }).from(sessions).where(eq(sessions.state, "old")).limit(500)';
const VERSIONS = 'const rows = await prisma.version.findMany({ where: { on: false }, take: 500 });';

typescriptRuleTester().run('no-unordered-query: a batch that is used up', rule, {
  valid: [
    drizzle(
      `const rows = await ${EXPIRED}; await db.delete(sessions).where(inArray(sessions.id, rows.map((row) => row.id))); return rows.length;`,
    ),
    drizzle(
      `const rows = await ${EXPIRED}; await db.update(sessions).set({ state: "gone" }).where(inArray(sessions.id, rows.map(({ id }) => id)));`,
    ),
    drizzle(`await db.delete(sessions).where(inArray(sessions.id, ${EXPIRED}));`),
    kysely(
      'await db.deleteFrom("job").where("id", "in", db.selectFrom("job").select("id").limit(n)).execute();',
    ),
    kysely(
      'const batch = db.selectFrom("job").select("id").limit(n); await db.deleteFrom("job").where("id", "in", batch).execute();',
    ),
    knex(
      'const ids = await db("job").where({ on: false }).limit(n).pluck("id"); await db("job").whereIn("id", ids).del();',
    ),
    prisma(
      `${VERSIONS} for (const row of rows) { await prisma.version.delete({ where: { id: row.id } }); }`,
    ),
    prisma(
      `${VERSIONS} for (const { id } of rows) { await prisma.version.update({ where: { id }, data: { on: true } }); }`,
    ),
    prisma(
      `${VERSIONS} return Promise.all(rows.map((row) => prisma.version.delete({ where: { id: row.id } })));`,
    ),
    prisma(
      `${VERSIONS} const ids = rows.map((row) => row.id); for (const id of ids) { await prisma.version.delete({ where: { id } }); } return ids;`,
    ),
    typeorm(
      'const rows = await repo.find({ where: { on: false }, take: 500 }); await repo.remove(rows);',
    ),
  ],
  invalid: [
    ...invalid('limit(500)', [
      drizzle(
        `const rows = await ${EXPIRED}; await db.delete(sessions).where(notInArray(sessions.id, rows.map((row) => row.id)));`,
      ),
      drizzle(
        `const rows = await ${EXPIRED}; await db.delete(messages).where(inArray(messages.id, rows.map((row) => row.id)));`,
      ),
      drizzle(
        `const [row] = await ${EXPIRED}; await db.delete(sessions).where(eq(sessions.id, row.id)); return row;`,
      ),
    ]),
    ...invalid('limit(n)', [
      kysely(
        'await db.deleteFrom("job").where("id", "not in", db.selectFrom("job").select("id").limit(n)).execute();',
      ),
      kysely(
        'await db.deleteFrom("job").where("id", "in", db.selectFrom("job").select("parent_id").limit(n)).execute();',
      ),
      knex(
        'const ids = await db("job").limit(n).select("id"); await db("job").where("on", n).update({ next: ids[0].id });',
      ),
    ]),
    ...invalid('take: 500', [
      prisma(
        `${VERSIONS} await prisma.version.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } }); return rows;`,
      ),
      prisma(
        `${VERSIONS} await prisma.version.deleteMany({ where: { id: { in: rows.map((row) => row.id) } } }); return rows.map((row) => row.name);`,
      ),
      prisma(
        `${VERSIONS} await prisma.version.deleteMany({ where: { id: { notIn: rows.map((row) => row.id) } } });`,
      ),
      prisma(
        `${VERSIONS} await prisma.version.update({ where: { id: n }, data: { parentId: rows[0].id } });`,
      ),
      prisma(`${VERSIONS} for (const row of rows) { log(row.id); }`),
    ]),
  ],
});

const MODEL = `${MONGOOSE}\nconst User = mongoose.models.User ?? mongoose.model('User', schema);`;

typescriptRuleTester().run('no-unordered-query: named options and Mongoose models', rule, {
  valid: [
    prisma(
      'const paging = { take: n }; paging["orderBy"] = { id: "asc" }; return prisma.a.findMany(paging);',
    ),
    prisma('const paging = { take: n }; paging[id] = n; return prisma.a.findMany(paging);'),
    prisma('const paging = { take: n }; order(paging); return prisma.a.findMany(paging);'),
    prisma('let paging = { take: n }; return prisma.a.findMany(paging);'),
    prisma('return prisma.a.findMany(n);'),
    prisma('const paging = { take: 1, where: { id } }; return prisma.a.findMany(paging);'),
    `${MODEL} export const f = (n) => User.find().skip(n).setOptions({ sort: "name" });`,
    `${MODEL} export const f = (n) => User.find({}, null, { skip: n, sort: "name" });`,
    `${MODEL} export const f = (n) => User.find({}, null, { ...n, skip: 1 });`,
    `${MODEL} export const f = (n) => User.find().limit(20);`,
    `${MODEL} export function f(n) { let query = User.find(); if (n) { query = query.sort("name"); } return query.skip(n); }`,
    `${MONGOOSE} export const f = (User, n) => User.find().skip(n);`,
    'const User = model("User"); export const f = (n) => User.find().skip(n);',
  ],
  invalid: [
    ...invalid('take: n', [
      prisma(
        'const paging = { take: n }; paging.where = { id }; const copy = { ...paging }; return prisma.a.findMany(paging);',
      ),
      prisma(
        'const paging = { take: n } as const; await prisma.b.findMany(paging); return prisma.a.findMany(paging);',
      ),
    ]),
    ...invalid('skip(n)', [
      `${MODEL} export const f = (n) => User.find({ on: true }).limit(20).skip(n);`,
      `${MODEL} export function f(n) { const query = User.find(); return query.skip(n); }`,
      `${MONGOOSE} export const User = model('User', schema); export const f = (n) => User.where("on").skip(n);`,
    ]),
    ...invalid('skip: n', [`${MODEL} export const f = (n) => User.find({}, null, { skip: n });`]),
  ],
});
