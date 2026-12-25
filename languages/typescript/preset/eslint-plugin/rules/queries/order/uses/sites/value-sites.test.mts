import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';

const DRIZZLE = `import { eq, inArray } from 'drizzle-orm';
import { db, jobs } from './db.ts';`;
const OPEN = 'db.select().from(jobs).where(eq(jobs.on, true))';
const drizzle = (body: string) => `${DRIZZLE}\nexport async function f(id, n) { ${body} }`;
const invalid = (form: string, codes: readonly string[]) =>
  codes.map((code) => ({ code, errors: [{ messageId: 'page' as const, data: { form } }] }));

typescriptRuleTester().run('no-unordered-query: the places where a result goes', rule, {
  valid: [
    drizzle(`const [row] = await ${OPEN}.limit(1); return row && n;`),
    drizzle(`const [row] = await ${OPEN}.limit(1); return (n || row) && true;`),
    drizzle(`const [, rows] = await Promise.all([n, ${OPEN}.limit(5)]); return rows.length;`),
    drizzle(
      `const [a] = await Promise.allSettled([${OPEN}.limit(5)]); if (a.status === 'rejected') throw a.reason; return Boolean(a.value[0]);`,
    ),
    drizzle(
      `const [, a] = await Promise.allSettled([n, ${OPEN}.limit(n + 1)]); if (a.status === 'rejected') throw n; if (a.value.length > n) throw id; return a.value;`,
    ),
    drizzle(
      `const [a] = await Promise.allSettled([${OPEN}.limit(5)]); const rows = a.status === 'fulfilled' ? a.value : []; return rows.length;`,
    ),
    drizzle(
      `const rows = await ${OPEN}.limit(5); for (const { id } of rows) await db.delete(jobs).where(eq(jobs.id, id));`,
    ),
  ],
  invalid: [
    ...invalid('limit(5)', [
      drizzle(`const all = await Promise.all([${OPEN}.limit(5)]); return all.length;`),
      drizzle(`const [a] = await Promise.all([n, ${OPEN}.limit(5)]); return a.length;`),
      drizzle(`const [, a] = await Promise.all([${OPEN}.limit(5), n]); return a.length;`),
      drizzle(`const [a] = await Promise.allSettled([${OPEN}.limit(5)]); return a.value;`),
      drizzle(`const [a] = await Promise.allSettled([${OPEN}.limit(5)]); return a.value[0];`),
      drizzle(`const [a] = await Promise.allSettled([${OPEN}.limit(5)]); return a;`),
      drizzle(`const [a] = await Promise.allSettled([${OPEN}.limit(5)]); return a.toString();`),
      drizzle(`const [{ value }] = await Promise.allSettled([${OPEN}.limit(5)]); return value;`),
      drizzle(`const all = await Promise.allSettled([${OPEN}.limit(5)]); return all.length;`),
      drizzle(`return (await Promise.race([${OPEN}.limit(5)])).length;`),
      drizzle(`const rows = await ${OPEN}.limit(5); return ids(rows.slice(0, 2));`),
      drizzle(
        `let row; const rows = await ${OPEN}.limit(5); for (row of rows) await db.delete(jobs).where(eq(jobs.id, row.id));`,
      ),
      drizzle(
        `const rows = await ${OPEN}.limit(5); await db.delete(jobs).where(inArray(jobs.id, rows.slice(0, 2)));`,
      ),
      drizzle('const rows = await db.select().from(sql`jobs`).limit(5); await use(rows);'),
      drizzle(
        'return db.select().from(jobs).innerJoin(open(), eq(jobs.id, id)).where(eq(jobs.id, id)).limit(5);',
      ),
    ]),
    ...invalid('limit(1)', [
      drizzle(
        'return db.select().from(jobs).innerJoin(open(), eq(jobs.id, id)).where(eq(jobs.id, id)).limit(1);',
      ),
    ]),
    ...invalid('take: 1', [
      "import { PrismaClient } from '@prisma/client';\nexport const first = (db: PrismaClient) => db.job.findMany({ take: 1 });",
    ]),
  ],
});
