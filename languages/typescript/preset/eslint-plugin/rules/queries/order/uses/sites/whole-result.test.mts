import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';

const HEAD = `import { eq } from 'drizzle-orm';
import { db, jobs } from './db.ts';
import { MAX } from './limits.ts';
const TWO = 2;`;
const JOBS = 'db.select().from(jobs).where(eq(jobs.on, true))';
const drizzle = (body: string) => `${HEAD}\nexport async function f(id, n) { ${body} }`;
const rows = (limit: string, rest: string) =>
  drizzle(`const rows = await ${JOBS}.limit(${limit}); ${rest}`);
const reported = (limit: string, rests: readonly string[]) =>
  rests.map((rest) => ({
    code: rows(limit, rest),
    errors: [{ messageId: 'page' as const, data: { form: `limit(${limit})` } }],
  }));

typescriptRuleTester().run('no-unordered-query: fewer rows than asked for', rule, {
  valid: [
    rows('2', 'return rows.length === 1 ? rows[0].id : null;'),
    rows('2', 'return rows.length !== 1 ? null : rows[0].id;'),
    rows('2', 'return 1 === rows.length ? rows[0].id : null;'),
    rows('0', 'return rows;'),
    drizzle(
      `n = Math.min(n, 9); const rows = await ${JOBS}.limit(n + 1); if (rows.length > n) throw id; return rows;`,
    ),
    drizzle(
      `for (;;) { const rows = await ${JOBS}.limit(n); if (rows.length < n) return rows; n *= 2; }`,
    ),
    drizzle(
      'const rows = await db.selectDistinct({ on: jobs.on }).from(jobs).limit(5); return rows.length < 5 ? rows : null;',
    ),
    `export async function f(pool) { return pool.query("select * from a limit 0"); }`,
    rows('2', 'if (rows.length === 1) return rows[0].id; return null;'),
    rows('2', 'if (rows.length !== 1) return null; const [row] = rows; return row.id;'),
    rows('2', 'if (rows.length > 1) { throw new Error("many"); } return rows[0];'),
    rows('2', 'if (rows.length >= 2) throw new Error("many"); return { ...rows[0] };'),
    rows('2', 'if (2 <= rows.length) throw new Error("many"); return rows[0];'),
    rows('2', 'if (rows.length === 2) return null; return rows[0];'),
    rows('2', 'if (rows.length !== 1 || !rows[0].id) return null; return n;'),
    rows(
      '2',
      'if (rows.length === 0) return null; else if (rows.length > 1) throw n; return rows[0];',
    ),
    rows('2', 'if (rows.length === 1) { n(); } else { return null; } return rows[0];'),
    rows('2', 'return n && rows.length < 2 && rows[0];'),
    rows('2', 'const [row] = rows; if (rows.length !== 1) return null; return row.id;'),
    rows('2', 'const one = rows.length === 1; return one ? rows[0] : null;'),
    rows('2', 'const count = rows.length; if (count > 1) throw n; return rows[0];'),
    rows('2', 'if (!(rows.length < 2)) throw n; for (const row of rows) await n(row);'),
    rows('TWO', 'return rows.length === 1 ? rows[0] : null;'),
    rows('MAX + 1', 'if (rows.length > MAX) throw n; return rows.map((row) => row.id);'),
    rows('n.max + 1', 'if (rows.length <= n.max) { return rows; } throw n;'),
    rows('n', 'if (rows.length === n) throw n; return rows;'),
    rows('n', 'return rows.length < n ? rows : [];'),
    drizzle(`return ${JOBS}.limit(2).then((all) => (all.length === 1 ? all[0] : null));`),
    drizzle(
      `const [all] = await Promise.all([${JOBS}.limit(2), n]); if (all.length !== 1) throw n; return all[0];`,
    ),
    `export async function f(prisma, id) { const rows = await prisma.job.findMany({ where: { id: { gt: id } }, take: 2 }); return rows.length === 1 ? rows[0] : null; }`,
    `export async function f(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 2", [id]); return rows.length === 1 ? rows[0] : null; }`,
    `export async function f(pool, id) { const found = await pool.query("select id from a where b = $1 limit 2", [id]); if (found.rows.length > 1) throw id; return found.rows[0]; }`,
  ],
  invalid: [
    ...reported('2', [
      'return rows.length > 0 ? rows[0] : null;',
      'if (rows.length > 2) throw n; return rows[0];',
      'if (rows.length > 1) n(rows); return rows[0];',
      'if (rows.length === 1) n(); return rows[0];',
      'return rows.length === 1 || rows[0];',
      'return rows.length !== 1 && rows[0];',
      'const first = rows[0].id; if (rows.length > 1) throw n; return first;',
      'if (n.length > 1) throw n; return rows[0];',
      'if (rows.length > 1 && n) throw n; return rows[0];',
      'if (rows.length > n) throw n; return rows[0];',
      'if (rows.size > 1) throw n; return rows[0];',
      'if (rows.length + 1) throw n; return rows[0];',
      'return rows.length === 1 ? null : rows[0];',
      'if (n) { if (rows.length > 1) throw n; } return rows[0];',
      'return (rows.length === 1) ?? rows[0];',
      'return rows[0] ? rows.length === 1 : rows[0].id;',
    ]),
    ...reported('MAX + 1', [
      'return rows.length > MAX ? rows.slice(0, MAX) : n;',
      'if (rows.length > n) throw n; return rows;',
      'if (rows.length > MAX + 1) throw n; return rows;',
    ]),
    {
      code: drizzle(
        `const rows = n; if (rows.length > 1) throw n; { const rows = await ${JOBS}.limit(2); return rows[0]; }`,
      ),
      errors: 1,
    },
    {
      code: drizzle(
        `const rows = await ${JOBS}.offset(n).limit(2); return rows.length === 1 ? rows[0] : null;`,
      ),
      errors: 1,
    },
    { code: rows('2).limit(5', 'return rows.length === 1 ? rows[0] : null;'), errors: 1 },
    { code: rows('n + 0', 'return rows;'), errors: 1 },
    { code: rows('2', 'const p = !p; if (p) return rows; return null;'), errors: 1 },
    { code: rows('2', 'const p = q; const q = p; if (p) return rows; return null;'), errors: 1 },
    { code: rows('n + 1', 'n = 9; if (rows.length > n) throw id; return rows;'), errors: 1 },
    {
      code: rows('2', 'const [a] = rows; return id.map((rows) => (rows.length < 2 ? a : null));'),
      errors: 1,
    },
    {
      code: drizzle(
        'const rows = await db.selectDistinctOn([jobs.on]).from(jobs).limit(5); return rows.length < 5 ? rows : null;',
      ),
      errors: 1,
    },
    ...[
      'const rows = await prisma.log.findMany({ where: { a: id }, take: 5, distinct: ["on"] });',
      'const rows = await db.selectFrom("log").distinctOn("a").selectAll().limit(5).execute();',
      'const rows = await db.execute("select distinct on (a) id from log limit 5");',
    ].map((query) => ({
      code: `export async function f(db, prisma, id) { ${query} return rows.length < 5 ? rows : null; }`,
      errors: 1,
    })),
    {
      code: `export async function f(pool, id) { const { rows } = await pool.query("select id from a where b = $1 limit 2", [id]); return rows[0]; }`,
      errors: 1,
    },
  ],
});
