import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';

const HEAD = `import { count, eq, max, sql } from 'drizzle-orm';
import { db, jobs } from './db.ts';`;
const selecting = (selection: string, rest = '') =>
  `${HEAD}\nexport async function f(id, n) { const [row] = await db.select({ top: ${selection} }).from(jobs).where(eq(jobs.team, id))${rest}.limit(1); return row; }`;
const knex = (chain: string) =>
  `import knex from 'knex';\nexport async function f(db, id) { return db('jobs').where({ team: id }).${chain}.limit(1); }`;
const invalid = (codes: readonly string[]) => codes.map((code) => ({ code, errors: 1 }));

typescriptRuleTester().run('no-unordered-query: one row that an aggregate gives', rule, {
  valid: [
    selecting('sql<number>`COALESCE(MAX(${jobs.version}), 0)`'),
    selecting('sql`SUM (${jobs.size})`, low: sql`MIN(${jobs.size})`'),
    selecting('max(jobs.version)'),
    selecting('count()'),
    selecting('sql`1`', '.groupBy(jobs.kind)'),
    knex("count('*')"),
    knex("select(db.raw('AVG(size)'))"),
  ],
  invalid: invalid([
    selecting('sql`MAX(${jobs.version})`, id: jobs.id'),
    `${HEAD}\nexport const f = () => db.select({}).from(jobs).limit(1);`,
    selecting('sql`COUNT(*)`', '.groupBy(jobs.kind)'),
    selecting('sql`MAX(${jobs.version}) OVER (PARTITION BY ${jobs.kind})`'),
    selecting('sql`(SELECT MAX(version) FROM runs WHERE runs.job = ${jobs.id})`'),
    selecting('sql`MAX(${jobs.version}) OVER recent`'),
    selecting('sql`MAX(${jobs.version}) Over (Partition By ${jobs.kind})`'),
    selecting('sql`(Select MAX(version) FROM runs WHERE runs.job = ${jobs.id})`'),
    selecting('sql`MAX(${jobs.version})`', '.union(n)'),
    selecting('sql`MAX(${jobs.version})`', '.unionAll(n)'),
    selecting('sql`MAX(${jobs.version})`', '.intersect(n)'),
    selecting('sql`MAX(${jobs.version})`', '.exceptAll(n)'),
    selecting('sql`UPPER(${jobs.name})`'),
    knex("select(db.raw('MAX(size)')).groupBy('kind')"),
    knex("select(db.raw('MAX(size)')).groupByRaw('kind')"),
  ]),
});
