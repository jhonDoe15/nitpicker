import { typescriptRuleTester } from '../../../test-support/rule-tester.mts';
import { rule } from './no-unordered-query.mts';

const DRIZZLE = `import { and, eq, inArray, or } from 'drizzle-orm';
import { db, sessions, users } from './db.ts';`;
const drizzle = (body: string) => `${DRIZZLE}\nexport async function f(id, n) { ${body} }`;
const knex = (body: string) =>
  `import knex from 'knex';\nexport async function f(db, id, n) { ${body} }`;
const typeorm = (body: string) =>
  `import { In, Repository } from 'typeorm';\nexport async function f(source, ctx, n) { ${body} }`;
const invalid = (form: string, codes: readonly string[]) =>
  codes.map((code) => ({ code, errors: [{ messageId: 'page' as const, data: { form } }] }));

const OF_USER = 'db.select().from(sessions).where(eq(sessions.userId, id))';

typescriptRuleTester().run('no-unordered-query: results that are handed on', rule, {
  valid: [
    drizzle(
      `const row = await ${OF_USER}.limit(1).then((rows) => rows[0] ?? null); if (row) return;`,
    ),
    drizzle(
      `const row = await ${OF_USER}.limit(1).then((rows) => { return rows[0]; }); return !row;`,
    ),
    drizzle(`const [row] = n ? await ${OF_USER}.limit(1) : []; return !!row;`),
    drizzle(`const [row] = await (n ? ${OF_USER}.limit(1) : []); return row !== undefined;`),
    drizzle(`const rows = (await ${OF_USER}.limit(n)) ?? []; return rows.length;`),
    drizzle(`const rows = await ${OF_USER}.limit(1); const row = rows[0] || null; return !!row;`),
    drizzle(
      `const [a, b] = await Promise.all([${OF_USER}.limit(1).then((rows) => rows[0] ?? null), n]); return Boolean(a) && b;`,
    ),
  ],
  invalid: invalid('limit(1)', [
    drizzle(`const row = await ${OF_USER}.limit(1).then((rows) => rows[0] ?? null); return row;`),
    drizzle(`return ${OF_USER}.limit(1).then((rows) => rows[0]).then((row) => !row);`),
    drizzle(`const [row] = n ? await ${OF_USER}.limit(1) : []; return row;`),
    drizzle(
      `const read = () => { const rows = await ${OF_USER}.limit(1); return rows; }; read();`,
    ).replace('const read = ()', 'const read = async ()'),
    drizzle(`const row = await ${OF_USER}.limit(1).finally((rows) => rows); return row[0];`),
    drizzle(`const row = await ${OF_USER}.limit(1).then(use, (rows) => rows[0]); return !row;`),
  ]),
});

typescriptRuleTester().run('no-unordered-query: one id in a named condition', rule, {
  valid: [
    drizzle(
      'const where = and(eq(sessions.id, id), eq(sessions.userId, n)); return db.select().from(sessions).where(and(where, eq(sessions.on, true))).limit(1);',
    ),
    drizzle(
      'const parts = [eq(sessions.id, id)]; if (n) parts.push(eq(sessions.on, true)); return db.select().from(sessions).where(and(...parts)).limit(1);',
    ),
    drizzle(
      'const table = sessions; return db.select().from(table).where(eq((table as any).id, id)).limit(1);',
    ),
  ],
  invalid: invalid('limit(1)', [
    drizzle(
      'const where = eq(sessions.userId, id); return db.select().from(sessions).where(where).limit(1);',
    ),
    drizzle(
      'const parts = [eq(sessions.id, id)]; return db.select().from(sessions).where(or(...parts, n)).limit(1);',
    ),
    drizzle(
      'const parts = [and(...parts)]; return db.select().from(sessions).where(and(...parts)).limit(1);',
    ),
    drizzle(
      'let where = eq(sessions.id, id); if (n) where = undefined; return db.select().from(sessions).where(where).limit(1);',
    ),
  ]),
});

typescriptRuleTester().run('no-unordered-query: batches written through a handle', rule, {
  valid: [
    knex(
      'for (;;) { const rows = await db("a").select("id").whereNull("on").limit(n); if (rows.length === 0) break; for (const row of rows) await db("a").where("id", "=", row.id).delete(); }',
    ),
    knex(
      'const rows = await db.select("id").from("a").whereNull("on").limit(n); for (const row of rows) await db("a").update({ on: n }).where("id", row.id);',
    ),
    typeorm(
      'const rows = await source.getRepository(ctx, Session).createQueryBuilder("s").where("s.old").take(n).getMany(); await source.getRepository(ctx, Session).remove(rows);',
    ),
    typeorm(
      'const rows = await source.getRepository(Session).find({ where: { old: true }, take: n }); await source.getRepository(Session).delete(rows.map((row) => row.id));',
    ),
  ],
  invalid: [
    ...invalid('limit(n)', [
      knex(
        'const rows = await db("a").select("id").whereNull("on").limit(n); for (const row of rows) await db("b").where("id", row.id).delete();',
      ),
    ]),
    ...invalid('take(n)', [
      typeorm(
        'const rows = await source.getRepository(ctx, Session).createQueryBuilder("s").where("s.old").take(n).getMany(); await source.getRepository(ctx, User).remove(rows);',
      ),
    ]),
  ],
});

const KYSELY = "import { Kysely } from 'kysely';";
const RUN = 'db.selectFrom("a").select("b").where("c", "=", id).limit(1)';
const kysely = (body: string) => `${KYSELY}\nexport async function f(db, id) { ${body} }`;
const plain = (body: string) => `export async function f(store, n) { ${body} }`;

typescriptRuleTester().run('no-unordered-query: queries that a function runs', rule, {
  valid: [
    kysely(`return takeFirst(db, ${RUN}) !== undefined;`),
    kysely(`const rows = await runQuery(db, ${RUN}); if (rows.length === 0) throw id;`),
    kysely(`const { rows } = await db.executeQuery(${RUN}.compile()); return rows.length > 0;`),
  ],
  invalid: invalid('limit(1)', [
    kysely(`return takeFirst(db, ${RUN});`),
    kysely(`return takeFirst(db, ${RUN})?.b;`),
    kysely(`return Boolean(db.wrap(${RUN}));`),
  ]),
});

typescriptRuleTester().run('no-unordered-query: find options of another library', rule, {
  valid: [
    plain('return store.findMany({ model: "session", limit: n });'),
    plain(
      'const options = { kind: "person", offset: n, limit: n }; return store.findMany(options);',
    ),
    plain('return store.findMany({ where: { on: true }, take: n, sort: "id" });'),
  ],
  invalid: invalid('take: n', [
    plain('return store.findMany({ where: { on: true }, distinct: ["a"], take: n });'),
  ]),
});
