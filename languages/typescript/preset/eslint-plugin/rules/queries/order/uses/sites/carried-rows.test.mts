import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule } from '../../no-unordered-query.mts';

const HEAD = `import { eq } from 'drizzle-orm';
import { Effect } from 'effect';
import { db, jobs } from './db.ts';`;
const JOBS = 'db.select().from(jobs).where(eq(jobs.on, true))';
const waits = (body: string) => `${HEAD}\nexport async function f(id, run, n) { ${body} }`;
const yields = (body: string) => `${HEAD}\nexport function* f(id, run, n) { ${body} }`;
const invalid = (codes: readonly string[]) => codes.map((code) => ({ code, errors: 1 }));

typescriptRuleTester().run('no-unordered-query: rows that a callback or generator gives on', rule, {
  valid: [
    waits(`const rows = await run(() => ${JOBS}.limit(1)); return rows.length > 0;`),
    waits(`const rows = await run(async () => await ${JOBS}.limit(1)); return rows.length > 0;`),
    waits(`const rows = await run(() => { return ${JOBS}.limit(1); }, n); return rows.length > 0;`),
    waits(
      `const found = await db.transaction(async (tx) => { const rows = await ${JOBS}.limit(1); return rows; }); if (found.length === 0) throw n;`,
    ),
    waits(
      `const rows = await run(() => ${JOBS}.limit(n + 1)); if (rows.length > n) throw id; return rows;`,
    ),
    waits(
      `const [rows, more] = await run(() => Promise.all([${JOBS}.limit(n + 1), ${JOBS}.limit(1)]), id); if (rows.length > n || more.length > 0) throw id; return rows;`,
    ),
    waits(`return run(() => ${JOBS}.limit(1)).then((rows) => rows.length);`),
    waits(
      `const rows = await run(() => ${JOBS}.limit(1), { again: () => id }); return rows.length;`,
    ),
    waits(
      `const rows = await run((tx, on) => tx.select().from(jobs).where(eq(jobs.on, on)).limit(1), id); return rows.length;`,
    ),
    waits(
      `const rows = await run(({ cursor = 1 }) => db.select().from(jobs).where(eq(jobs.at, cursor)).limit(1)); return rows.length;`,
    ),
    waits(
      `const rows = await run((on) => db.select().from(jobs).where(sql\`${'${jobs.on}'} = ${'${on}'} and ${'${jobs.at}'} <> ${'${on}'} and data ->> ${'${on}'} = 1\`).limit(1)); return rows.length;`,
    ),
    yields(`const rows = yield* ${JOBS}.limit(1); return rows.length > 0;`),
    yields(`const row = yield* ${JOBS}.limit(1).get(); if (row === undefined) return n;`),
    yields(`const [row] = yield* run(() => ${JOBS}.limit(1)); return row !== undefined;`),
    yields(
      `const rows = yield* Effect.tryPromise(() => ${JOBS}.limit(1)); if (rows.length === 0) return n;`,
    ),
    yields(
      `const rows = yield* Effect.tryPromise({ try: () => ${JOBS}.limit(1), catch: n }); return rows.length;`,
    ),
    yields(
      `const rows = yield* id.query((tx) => ${JOBS}.limit(1)).pipe(Effect.mapError((e) => n(e)), Effect.withSpan("n")); return rows.length > 0;`,
    ),
    yields(
      `return yield* id.query((tx) => ${JOBS}.limit(1)).pipe(Effect.orDie, Effect.map((rows) => rows.length > 0));`,
    ),
    yields(
      `return yield* id.query((tx) => ${JOBS}.limit(1)).pipe(Effect.map((rows) => rows.length > 0));`,
    ),
    yields(
      `const [a, b] = yield* Effect.all([${JOBS}.limit(1), ${JOBS}.limit(1)]); return a.length + b.length;`,
    ),
    yields(
      `const rows = yield* Effect.gen(function* () { return yield* ${JOBS}.limit(1); }); return rows.length;`,
    ),
  ],
  invalid: invalid([
    waits(`return run(() => ${JOBS}.limit(1));`),
    waits(`const rows = await run(() => ${JOBS}.limit(1)); return rows[0];`),
    waits(`const rows = await run(n, () => ${JOBS}.limit(1)); return rows.length;`),
    waits(`const rows = await id.map(() => ${JOBS}.limit(1)); return rows.length;`),
    waits(`const rows = await run({ next: () => ${JOBS}.limit(1) }); return rows.length;`),
    waits(`const rows = run(() => ${JOBS}.limit(1)); return rows.length;`),
    waits(
      `const rows = await run(() => ${JOBS}.limit(9), (list) => id(list)); return rows.length;`,
    ),
    waits(
      `const use = (list) => id(list); const rows = await run(() => ${JOBS}.limit(9), use); return rows.length;`,
    ),
    waits(
      `function use(list) { return id(list); } const rows = await run(() => ${JOBS}.limit(9), use); return rows.length;`,
    ),
    waits(
      `const [rows] = await run(() => Promise.all([${JOBS}.limit(9)]), (list) => id(list)); return rows.length;`,
    ),
    ...[
      'where(gt(jobs.id, after)).limit(9)',
      'where(after ? lte(jobs.id, after.id) : undefined).limit(9)',
      "where('id', '>', after).limit(9)",
      'where({ id: { gt: after } }).limit(9)',
      'where({ id: MoreThan(after) }).limit(9)',
      'where(sql`${jobs.id} > ${after}`).limit(9)',
      'where(sql`${jobs.id} <= ${after}`).limit(9)',
      'limit(9).offset(after * 9)',
    ].map((page) =>
      waits(
        `const rows = await run((after) => db.select().from(jobs).${page}); return rows.length;`,
      ),
    ),
    waits(
      `const rows = await run(({ after }) => n.run(() => db.select().from(jobs).where(gt(jobs.id, after)).limit(9))); return rows.length;`,
    ),
    waits(`const load = run(() => ${JOBS}.limit(1)); return load();`),
    waits(`const rows = await run(() => ${JOBS}.limit(n + 1)); return rows.slice(0, n);`),
    waits(`const [rows] = run(() => Promise.all([${JOBS}.limit(1)])); return rows.length;`),
    waits(
      `const [rows] = await id.map(() => Promise.all([${JOBS}.limit(1)])); return rows.length;`,
    ),
    waits(`await n(() => { const rows = ${JOBS}.limit(1); return id; });`),
    yields(`const rows = yield ${JOBS}.limit(1); return rows.length;`),
    yields(`const rows = yield* ${JOBS}.limit(1); return rows[0];`),
    yields(
      `const rows = yield* id.query(() => ${JOBS}.limit(1)).pipe(Effect.option); return rows.length;`,
    ),
    yields(`const rows = yield* id.query(() => ${JOBS}.limit(1)).pipe(n); return rows.length;`),
    yields(
      `const rows = yield* id.query(() => ${JOBS}.limit(1)).pipe(Effect.either(n)); return rows.length;`,
    ),
    yields(`return yield* id.query(() => ${JOBS}.limit(1)).pipe(Effect.map((rows) => rows[0]));`),
    yields(
      `const rows = yield* id.query(() => ${JOBS}.limit(1)).pipe(Effect.orDie()).pipe(n); return rows.length;`,
    ),
  ]),
});
