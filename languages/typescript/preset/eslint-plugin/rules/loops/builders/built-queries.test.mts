import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const STORE = [
  "import type { Knex } from 'knex';",
  'export type Filter = { key: string; value: string };',
  'export function base(db: Knex) {',
  "  return db('users').where({ active: true });",
  '}',
  'export type Query = ReturnType<typeof base>;',
  'export function narrowed(query: Query, filter: Filter) {',
  '  return query.where({ [filter.key]: filter.value });',
  '}',
  'export function counted(db: Knex): Promise<unknown> & { done?: boolean } {',
  "  return db('users').where({ id: 2 }).then((rows) => rows);",
  '}',
  'export function byId(db: Knex) {',
  "  return db('users').where({ id: 1 });",
  '}',
].join('\n');
const HEADER = [
  "import type { Knex } from 'knex';",
  "import { base, byId, counted, narrowed, type Filter } from './store';",
  'declare const db: Knex;',
  'declare const dbs: Knex[];',
  'declare const filters: Filter[];',
  'declare function use(value: unknown): void;',
].join('\n');
const FETCHED = 'const answer: any = await fetch(`/users?${String({ after })}`);';
const SILENT = [
  [
    'a query folded over filters',
    'use(await filters.reduce((all, each) => narrowed(all, each), base(db)));',
  ],
  [
    'a query folded in a block',
    'use(await filters.reduce((all, each) => { return narrowed(all, each); }, base(db)));',
  ],
  [
    'a query extended in a loop and run after it',
    'let query = base(db); for (const each of filters) { query = narrowed(query, each); } use(await query);',
  ],
  [
    'a query built in the loop whose next step is a page',
    'let page = 0; while (true) { const query = base(db); const rows = await query.where({ page }); if ((rows ?? []).length < 9) { break; } page += 1; }',
  ],
  ['queries that are only built', 'const built = dbs.map(byId); use(built.length);'],
  [
    'pages by number whose rows are read from the answer',
    'for (let page = 1; page < 20; page++) { const answer: any = await db("users").where({ page }); const rows = answer.data; if (rows.length < 9) { break; } }',
  ],
  [
    'a cursor in a loop with a limit',
    `let after = ''; for (let step = 0; step < 9; step++) { ${FETCHED} after = answer.endCursor; if (after === '') { return; } }`,
  ],
];
const REPORTED = [
  ['a promise with a field of its own', 'for (const each of dbs) { use(await counted(each)); }'],
  ['a built query that is awaited', 'for (const each of dbs) { use(await byId(each)); }'],
  [
    'a built query that is awaited later',
    'for (const each of dbs) { const query = byId(each); use(await query); }',
  ],
  ['built queries that run at once', 'use(await Promise.all(dbs.map(byId)));', 'concurrentQuery'],
  [
    'a page number in a loop that reads every page',
    'for (let page = 1; page < 20; page++) { use(await db("users").where({ page })); }',
  ],
  [
    'a cursor in a loop that never ends early',
    `let after = ''; for (let step = 0; step < 9; step++) { ${FETCHED} after = answer.endCursor; }`,
    'request',
  ],
];

const { tester, typed } = typedIoProject('built-queries', STORE);

function cased([name = '', statements = '']: readonly string[]) {
  return { name, ...typed(`${HEADER}\nexport async function run() { ${statements} }`) };
}

tester.run('no-io-in-loop with helpers that build a query', ioInLoop, {
  valid: SILENT.map(cased),
  invalid: REPORTED.map((row) => ({ ...cased(row), errors: [{ messageId: row[2] ?? 'query' }] })),
});
