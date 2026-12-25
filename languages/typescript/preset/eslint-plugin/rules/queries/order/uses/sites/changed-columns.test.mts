import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';

const DRIZZLE = `import { and, eq, inArray, isNull, sql } from 'drizzle-orm';
import { db, jobs, activeOnly } from './db.ts';`;
const drizzle = (body: string) =>
  `${DRIZZLE}\nexport async function f(kind, n, values) { ${body} }`;
const kysely = (body: string) =>
  `import { Kysely } from 'kysely';\nexport async function f(db, kind, n) { ${body} }`;
const knex = (body: string) =>
  `import knex from 'knex';\nexport async function f(db, kind, n) { ${body} }`;
const typeorm = (body: string) =>
  `import { Repository } from 'typeorm';\nexport async function f(repo, name, n) { ${body} }`;
const prisma = (body: string) => `export async function f(prisma, kind, n) { ${body} }`;
const invalid = (form: string, codes: readonly string[]) =>
  codes.map((code) => ({ code, errors: [{ messageId: 'page' as const, data: { form } }] }));

const batch = (where: string) => `const rows = await db.select().from(jobs)${where}.limit(100);`;
const update = (data: string) =>
  `await db.update(jobs).set(${data}).where(inArray(jobs.id, rows.map((row) => row.id)));`;
const ROWS = 'const rows = await prisma.job.findMany({ where: { kind }, take: 100 });';
const FOUND = 'const rows = await repo.find({ where: { name }, take: 100 });';

typescriptRuleTester().run('no-unordered-query: updates that use up a batch', rule, {
  valid: [
    drizzle(`${batch('.where(eq(jobs.kind, kind))')} ${update('{ kind: "done" }')}`),
    drizzle(`${batch('.where(sql`seen_at is null`)')} ${update('{ seenAt: n }')}`),
    drizzle(
      `${batch('.where(and(n ? eq(jobs.kind, kind) : undefined, isNull(jobs.seenAt)))')} ${update('{ seenAt: n }')}`,
    ),
    drizzle(
      `const where = [isNull(jobs.seenAt)]; ${batch('.where(and(...where))')} ${update('{ seenAt: n }')}`,
    ),
    drizzle(`${batch('.where(n && isNull(jobs.seenAt))')} ${update('{ seenAt: n }')}`),
    drizzle(`${batch('.where(isNull(jobs.seenAt) || values)')} ${update('{ seenAt: n }')}`),
    drizzle(`${batch('.where(eq(jobs.kind, kind))')} ${update('{ [n]: 1 }')}`),
    drizzle(
      `${batch('.where(eq(jobs.kind, kind))')} await db.update(jobs).set().where(inArray(jobs.id, rows.map((row) => row.id)));`,
    ),
    drizzle(`${batch('.where(values)')} ${update('{ seenAt: n }')}`),
    drizzle(`${batch('.where(activeOnly(jobs))')} ${update('{ seenAt: n }')}`),
    drizzle(`${batch('.where(eq(jobs.kind, kind))')} ${update('values')}`),
    drizzle(`${batch('.where(eq(jobs.kind, kind))')} ${update('{ ...values }')}`),
    kysely(
      'const rows = await db.selectFrom("job").selectAll().where((eb) => eb("seen", "=", false)).limit(100).execute(); await db.updateTable("job").set((eb) => ({ seen: true })).where("id", "in", rows.map((row) => row.id)).execute();',
    ),
    kysely(
      'const rows = await db.selectFrom("job").selectAll().where((eb) => { log(eb); return eb("on", "=", n); }).limit(100).execute(); await db.updateTable("job").set("seen", true).where("id", "in", rows.map((row) => row.id)).execute();',
    ),
    kysely(
      'let query = db.selectFrom("job").selectAll(); if (n) { query = query.where("seen", "=", false); } const rows = await query.limit(100).execute(); await db.updateTable("job").set({ seen: true }).where("id", "in", rows.map((row) => row.id)).execute();',
    ),
    kysely(
      'await db.deleteFrom("job").where("id", "in", (eb) => eb.selectFrom("job").select("id").where("at", "<", n).limit(500)).execute();',
    ),
    knex(
      'const ids = await db("job").where({ kind }).limit(n).pluck("id"); await db("job").whereIn("id", ids).update("kind", n);',
    ),
    prisma(
      `const rows = await prisma.job.findMany({ where: { AND: [{ seen: false }, n] }, take: 100 }); for (const { id } of rows) await prisma.job.update({ where: { id }, data: { on: true } });`,
    ),
    prisma(
      `const rows = await prisma.job.findMany({ ...n, take: 100, where: { kind } }); for (const { id } of rows) await prisma.job.update({ where: { id }, data: { on: true } });`,
    ),
    prisma(
      'const rows = await prisma.job.findMany({ where: { [n]: 1 }, take: 100 }, n); for (const { id } of rows) await prisma.job.update({ where: { id }, data: { on: true } });',
    ),
    typeorm(`${FOUND} await repo.update(rows.map((row) => row.id), { name: "gone" });`),
    typeorm(`${FOUND} await repo.update(rows.map((row) => row.id), n);`),
    typeorm(`${FOUND} for (const row of rows) await repo.update({ id: row.id }, { name: n });`),
    typeorm(
      'while (n) { const [row] = await repo.find({ where: { name }, take: 1 }); if (!row) return; await repo.delete(row.id); }',
    ),
  ],
  invalid: [
    ...invalid('limit(100)', [
      drizzle(`${batch('.where(eq(jobs.kind, kind))')} ${update('{ seenAt: n }')}`),
      drizzle(`${batch('')} ${update('{ seenAt: n }')}`),
      drizzle(
        `${batch('')} await db.delete(jobs).where(inArray(jobs.id, rows.map((row) => row.id))); return n ? rows : [];`,
      ),
      drizzle(
        `const where = eq(jobs.kind, kind); ${batch('.where(and(where, null))')} ${update('{ seenAt: n }')}`,
      ),
      kysely(
        'const rows = await db.selectFrom("job").selectAll().where("kind", "=", kind).limit(100).execute(); await db.updateTable("job").set({ seen: true }).where("id", "in", rows.map((row) => row.id)).execute();',
      ),
    ]),
    ...invalid('take: 100', [
      prisma(
        `${ROWS} for (const { id } of rows) await prisma.job.update({ where: { id }, data: { seen: true } });`,
      ),
      prisma(
        'const rows = await prisma.job.findMany({ where: { OR: [{ kind }, { on: n }] }, take: 100 }); for (const { id } of rows) await prisma.job.update({ where: { id }, data: { seen: true } });',
      ),
      typeorm(`${FOUND} await repo.update(rows.map((row) => row.id), { seen: true });`),
    ]),
    ...invalid('limit(1)', [
      drizzle(
        'const [row] = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(1); await db.update(jobs).set({ kind: "done" }).where(eq(jobs.id, row.id)); log(row.name);',
      ),
      drizzle(
        'for (const kind of values) { const [row] = await db.select().from(jobs).where(eq(jobs.kind, kind)).limit(1); await db.delete(jobs).where(eq(jobs.id, row.id)); }',
      ),
    ]),
    ...invalid('take: 1', [
      typeorm(
        'const [row] = await repo.find({ where: { name }, take: 1 }); await repo.update(row.id, { name: n });',
      ),
    ]),
  ],
});

typescriptRuleTester().run('no-unordered-query: functions that get a query', rule, {
  valid: [
    drizzle(`${batch('')} expect(rows).toHaveLength(1);`),
    kysely(
      'const row = await executeTakeFirst(db.selectFrom("job").selectAll().limit(1)); return !!row;',
    ),
  ],
  invalid: invalid('limit(100)', [
    drizzle(
      'const ok = await exportRows(db.select().from(jobs).limit(100)); if (!ok) throw new Error("no");',
    ),
    drizzle('const ok = await runExport(db.select().from(jobs).limit(100)); return !!ok;'),
    drizzle(`${batch('')} expect(rows).toEqual([n]);`),
    drizzle(`${batch('')} check(rows).toHaveLength(1);`),
  ]),
});
