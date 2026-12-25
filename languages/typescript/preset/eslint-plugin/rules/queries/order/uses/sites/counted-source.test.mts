import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';

const HEAD = `import { count, eq, sql } from 'drizzle-orm';
import { db, jobs, teams } from './db.ts';`;
const SOME = 'db.select({ id: jobs.id }).from(jobs).where(eq(jobs.on, true)).limit(100).as("some")';
const drizzle = (body: string) => `${HEAD}\nexport async function f(id, n) { ${body} }`;
const kysely = (body: string) =>
  `import { Kysely } from 'kysely';\nexport async function f(db: Kysely<any>, n) { ${body} }`;
const OLD = 'db.selectFrom("job").select("id").where("on", "=", true).limit(100).as("some")';

typescriptRuleTester().run('no-unordered-query: a page that is only counted', rule, {
  valid: [
    drizzle(`return db.select({ total: count() }).from(${SOME});`),
    drizzle(
      `const [row] = await db.select({ n: sql<number>\`count(*)::int\` }).from(${SOME}); return row.n;`,
    ),
    drizzle(
      `const some = ${SOME}; return db.select({ n: sql\`count(*)\`.mapWith(Number) }).from(some);`,
    ),
    kysely(
      `return db.selectFrom(${OLD}).select((eb) => eb.fn.countAll<number>().as("n")).executeTakeFirstOrThrow();`,
    ),
  ],
  invalid: [
    `return db.select().from(${SOME});`,
    `return db.select({ total: count(), id: n.id }).from(${SOME});`,
    `return db.select({ total: count(jobs.name) }).from(${SOME});`,
    `return db.select({ total: count(), ...n }).from(${SOME});`,
    `return db.select({ total: count() }).from(${SOME}).where(eq(n.id, id));`,
    `return db.select({ total: count() }).from(teams).innerJoin(${SOME}, eq(teams.id, id));`,
    `return db.select({ total: count() }).from(teams, ${SOME});`,
    `return ${SOME};`,
  ].map((body) => ({ code: drizzle(body), errors: 1 })),
});
