import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { IO_PACKAGES } from '../../../test-support/projects/io-packages.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const HEADER = [
  "import knex from 'knex';",
  "const db = knex({ client: 'pg' });",
  'declare const rows: { id: string; from: number; to: number; first(): number; last(): number; size(): number }[];',
  'declare const ids: string[];',
  'declare const pages: number[];',
  'declare const ranges: Map<string, [number, number]>;',
  'declare const total: number;',
  'declare function planOf(row: unknown): string[];',
  'declare function startOf(page: number): number;',
  'declare function rangeOf(row: unknown): [number, number];',
  'declare function boundsOf(row: unknown): { from: number; to: number };',
  'declare function spanOf(row: unknown): { start: number; length: number };',
  'declare function use(...values: unknown[]): any;',
].join('\n');
const SAVE = "await db('runs').where({ id: row.id }).update({ left });";
const FIND = "await db('users').whereIn('id', part).del();";

const { tester, typed } = typedIoProject('part-slices', '', {}, { knex: IO_PACKAGES.knex });

type Row = readonly [string, string];

const SILENT: readonly Row[] = [
  [
    'a start that the for loop counts up',
    `for (let i = 0; i < total; i += 500) { const part = ids.slice(i, i + 500); ${FIND} }`,
  ],
  [
    'a start that a while loop raises',
    `let start = 0; while (start < total) { const part = ids.slice(start, start + 500); ${FIND} start += 500; }`,
  ],
  [
    'a start that takes over the end',
    `let start = 0; for (const row of rows) { const end = start + planOf(row).length; const part = ids.slice(start, end); ${FIND} start = end; }`,
  ],
  [
    'a start computed from the index of the pass',
    `await Promise.all(rows.map(async (row, page) => { const start = startOf(page); const part = ids.slice(start, start + 500); ${FIND} }));`,
  ],
  [
    'a start computed from the number of a page',
    `for (const page of pages) { const part = ids.slice(startOf(page), startOf(page + 1)); ${FIND} }`,
  ],
  [
    'an end that a function of the counter gives',
    `for (let i = 0; i < pages.length; i += 1) { const part = ids.slice(startOf(i), Math.min(startOf(i + 1), total)); ${FIND} }`,
  ],
  [
    'an item that holds its own start and end',
    `for (const row of rows) { const part = ids.slice(row.from, Number(row.to)); ${FIND} }`,
  ],
  [
    'a range that is looked up for the item',
    `for (const id of ranges.keys()) { const [from, to] = ranges.get(id)!; const part = ids.slice(from, to); ${FIND} }`,
  ],
  [
    'a range that a function gives for the item',
    `for (const row of rows) { const [from, to] = rangeOf(row); const part = ids.slice(from, to); ${FIND} }`,
  ],
  [
    'a range with names that a function gives for the item',
    `for (const row of rows) { const { from, to } = boundsOf(row); const part = ids.slice(from, Math.min(to, total)); ${FIND} }`,
  ],
  [
    'a range that a function gives for the item in one value',
    `for (const row of rows) { const range = boundsOf(row); const part = ids.slice(range.from, range.to); ${FIND} }`,
  ],
  [
    'a range that a function gives as a start and a length',
    `for (const row of rows) { const range = spanOf(row); const part = ids.slice(range.start, range.start + range.length); ${FIND} }`,
  ],
  [
    'a start and an end that methods of the item give',
    `for (const row of rows) { const part = ids.slice(row.first(), row.last()); ${FIND} }`,
  ],
  [
    'a start after what is already done',
    `const done: string[] = []; for (const row of rows) { const part = ids.slice(done.length, done.length + 500); ${FIND} done.push(...part); }`,
  ],
  [
    'the last items of a chunk',
    `for (const some of rows.map(planOf)) { const end = some.length; const part = some.slice(end - 500, end); ${FIND} }`,
  ],
];

const REPORTED: readonly (readonly [...Row, string?])[] = [
  [
    'a start computed from the item',
    `for (const row of rows) { const reached = planOf(row).length; const left = ids.slice(reached); ${SAVE} }`,
  ],
  [
    'a start computed from the item in two steps',
    `for (const row of rows) { const plan = planOf(row); const reached = plan.length; const left = ids.slice(reached).map((table) => ({ table })); ${SAVE} }`,
  ],
  [
    'a start computed in the call',
    `for (const row of rows) { const left = ids.slice(row.id.length); ${SAVE} }`,
  ],
  [
    'a start and an end computed from the item',
    `for (const row of rows) { const start = row.id.length; const left = ids.slice(start, start + 5); ${SAVE} }`,
  ],
  [
    'a rest of the list that belongs to the item',
    `for (const row of rows) { const left = planOf(row).slice(row.id.length); ${SAVE} }`,
  ],
  [
    'a start computed from the item in a callback',
    `await Promise.all(rows.map(async (row) => { const left = ids.slice(planOf(row).length); ${SAVE} }));`,
    'concurrentQuery',
  ],
  [
    'a start computed from an item that is taken by its number',
    `for (let i = 0; i < rows.length; i += 1) { const row = rows[i]!; const left = ids.slice(planOf(rows[i]).length); ${SAVE} }`,
  ],
  [
    'one number of a result as the start and the end',
    `for (const row of rows) { const { from } = boundsOf(row); const left = ids.slice(from, from + 5); ${SAVE} }`,
  ],
  [
    'two lengths of one result',
    `for (const row of rows) { const plan = planOf(row); const left = ids.slice(plan.length, plan.length + 5); ${SAVE} }`,
  ],
  [
    'a size of the item as the start',
    `for (const row of rows) { const left = ids.slice(row.size()); ${SAVE} }`,
  ],
  [
    'a start that is set anew for each item',
    `let reached = 0; for (const row of rows) { reached = planOf(row).length; const left = ids.slice(reached); ${SAVE} } use(reached);`,
  ],
];

const cased = ([name, code]: Row) => ({
  name,
  ...typed(`${HEADER}\nexport async function run() { ${code} }`),
});

tester.run('no-io-in-loop with a part cut from a list', ioInLoop, {
  valid: SILENT.map(cased),
  invalid: REPORTED.map(([name, code, messageId]) => ({
    ...cased([name, code]),
    errors: [{ messageId: messageId ?? 'query' }],
  })),
});
