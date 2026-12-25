import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { IO_PACKAGES } from '../../../test-support/projects/io-packages.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const PACKAGES = {
  knex: IO_PACKAGES.knex,
  'drizzle-orm': [
    'export declare function getTableName<T extends { name: string }>(table: T): any;',
    'export declare function getTableColumns(table: any): any;',
  ].join('\n'),
  '@supabase/supabase-js': [
    'type Answer = { data: any; error: any };',
    'export interface Rows extends PromiseLike<Answer> {',
    '  select(columns?: string): Rows;',
    '  upsert(rows: object | object[]): Rows;',
    '  gt(column: string, value: unknown): Rows;',
    '  limit(count: number): Rows;',
    '}',
    'export declare class SupabaseClient {',
    '  from(table: string): Rows;',
    '  auth: { getSession(): Promise<Answer>; startAutoRefresh(): Promise<void>; getUser(token: string): Promise<Answer> };',
    '}',
  ].join('\n'),
  '@octokit/rest': [
    'type Issues = { data: { id: number }[]; url: string };',
    'export declare class Octokit {',
    '  log: { info(message: string): any; debug(message: string): any };',
    '  graphql(query: string, values?: object): Promise<any>;',
    '  paginate: { iterator(route: string): AsyncIterable<Issues> };',
    '}',
  ].join('\n'),
};
const HEADER = [
  "import type { Knex } from 'knex';",
  "import { getTableColumns, getTableName } from 'drizzle-orm';",
  "import type { SupabaseClient } from '@supabase/supabase-js';",
  "import type { Octokit } from '@octokit/rest';",
  'declare const db: Knex;',
  'declare const supabase: SupabaseClient;',
  'declare const octokit: Octokit;',
  'declare const ids: string[];',
  'declare const rows: { id: string }[];',
  'declare const tables: any[];',
  'declare const query: string;',
  'declare const day: any;',
  'declare function use(...values: unknown[]): any;',
  'declare function last(items: any[]): any;',
  'class Walk { hasNextPage = true; endCursor: any; seen: any[] = []; add(answer: any) { this.endCursor = answer.cursor; } }',
].join('\n');
const AFTER = 'supabase.from("users").select().gt("id", from).limit(500)';
const PAGES = 'octokit.paginate.iterator("GET /issues")';
const ASK = 'const answer = await octokit.graphql(query, { cursor: walk.endCursor });';

const { tester, typed } = typedIoProject('client-loops', '', {}, PACKAGES);

function walked(ending: string, next: string) {
  return `let from = ""; while (true) { const { data } = await ${AFTER}; ${ending} use(data); from = ${next}; }`;
}

const SILENT = [
  ['the log of a client', 'for (const id of ids) { octokit.log.info(id); octokit.log.debug(id); }'],
  [
    'the name of a table',
    'for (const table of tables) { use(getTableName(table), getTableColumns(table)); }',
  ],
  [
    'the session that the client holds',
    'for (const id of ids) { use(id, await supabase.auth.getSession()); await supabase.auth.startAutoRefresh(); }',
  ],
  ['pages after the last row', walked('if (!data?.length) break;', 'data[data.length - 1].id')],
  ['pages after the row at the end', walked('if (data.length === 0) break;', 'data.at(-1).id')],
  ['pages after the row a helper gives', walked('if (data.length < 500) break;', 'last(data).id')],
  [
    'pages after a last row that is kept first',
    `let from = ""; for (;;) { const { data } = await ${AFTER}; const found = data ?? []; const end = found[found.length - 1]; if (found.length < 500) return; from = end.id; }`,
  ],
  [
    'pages after the last row of an answer',
    `let from = ""; while (true) { const res = await ${AFTER}; if (!res.data?.length) break; from = res.data[res.data.length - 1].id; }`,
  ],
  [
    'a cursor in an object that reads the answer',
    `const walk = new Walk(); while (walk.hasNextPage) { ${ASK} walk.add(answer); }`,
  ],
  [
    'a cursor in an object that is assigned',
    `const walk: any = { hasNextPage: true }; while (walk.hasNextPage) { ${ASK} walk.hasNextPage = answer.more; walk.endCursor = answer.cursor; }`,
  ],
  [
    'a cursor that its own class keeps',
    'class Reader { hasNextPage = true; endCursor: any; async all() { while (this.hasNextPage) { const answer = await octokit.graphql(query, { cursor: this.endCursor }); const { page } = answer; this.hasNextPage = page.more; this.endCursor = page.cursor; } } } use(Reader);',
  ],
  [
    'a cursor in an object of a loop without a test',
    `const walk: any = {}; let seen; for (;;) { ${ASK} seen = answer.id; walk.endCursor = answer.cursor; if (!walk.endCursor) break; } use(seen);`,
  ],
  [
    'a cursor in an object that ends the loop',
    `const walk: any = {}; while (true) { ${ASK} walk.endCursor = answer.cursor; if (!walk.endCursor) break; }`,
  ],
  [
    'a page written whole',
    `for await (const page of ${PAGES}) { await supabase.from("issues").upsert(page.data.map((each) => ({ id: each.id }))); }`,
  ],
  [
    'a page of a kept iterator',
    `const pages = ${PAGES}; for await (const { data } of pages) { await supabase.from("issues").upsert(data); }`,
  ],
  ['queries that nobody runs', 'ids.map((id) => db("users").where({ id }));'],
  [
    'queries that are only counted',
    'const built = ids.map((id) => { return db("users").where({ id }); }); use(built.length);',
  ],
];
const REPORTED = [
  ['a user looked up by token', 'for (const id of ids) { use(await supabase.auth.getUser(id)); }'],
  [
    'one row per page',
    walked('if (!data?.length) break;', 'data[data.length - 1].id').replace('500', '1'),
  ],
  ['a walk down the first child', walked('if (!data?.length) break;', 'data[0].id')],
  ['pages that never end', walked('', 'data[data.length - 1].id')],
  [
    'pages after the last row for each item',
    'let from = ""; let at = 0; while (at < ids.length) { const id = ids[at++]; const { data } = await supabase.from(id).select().gt("id", from).gt("owner", id).limit(500); if (!data.length) break; from = data[data.length - 1].id; }',
  ],
  [
    'an item of the object that holds the cursor',
    'const walk = new Walk(); while (walk.hasNextPage) { const id = ids.shift(); const answer = await octokit.graphql(query, { id, cursor: walk.endCursor }); walk.add(answer); }',
    'request',
  ],
  [
    'an object whose cursor never moves',
    `const walk = new Walk(); let at = 0; while (at < 9) { ${ASK} use(answer); at++; }`,
    'request',
  ],
  [
    'an object with a cursor in a list',
    `for (const walk of tables) { ${ASK} walk.endCursor = answer.cursor; if (!walk.endCursor) break; }`,
    'request',
  ],
  [
    'an address read from each page',
    `for await (const page of ${PAGES}) { await supabase.from("pages").upsert({ url: page.url }); }`,
  ],
  [
    'an item kept in a constant beside a cursor',
    'let token = day; for (let i = 0; i < rows.length; i++) { const row = rows[i]; const answer = await octokit.graphql(query, { id: row.id, token }); token = answer.token; if (!token) break; }',
    'request',
  ],
  [
    'a field of an item kept in a constant',
    'let token = day; for (let i = 0; i < rows.length; i++) { const row = rows[i]; const { id } = row; const answer = await octokit.graphql(query, { id, token }); token = answer.token; if (!token) break; }',
    'request',
  ],
  [
    'an item kept in a constant beside a page number',
    'for (let page = 0; page < rows.length; page++) { const row = rows[page]; const found: any = await db("users").where({ page, id: row.id }); if (found.length < 1) break; }',
  ],
  [
    'queries that are handed on',
    'const built = ids.map((id) => db("users").where({ id })); use(await Promise.all(built));',
    'concurrentQuery',
  ],
  [
    'queries that run one by one',
    'for (const id of ids) { use(await db("users").where({ id })); }',
  ],
  ['queries that an async callback runs', 'ids.map(async (id) => db("users").where({ id }));'],
];

tester.run('no-io-in-loop with loops around a client', ioInLoop, {
  valid: SILENT.map(([name = '', code = '']) => ({ name, ...typed(scripted(code)) })),
  invalid: REPORTED.map(([name = '', code = '', messageId = 'query']) => ({
    name,
    ...typed(scripted(code)),
    errors: [{ messageId }],
  })),
});

function scripted(statements: string) {
  return `${HEADER}\nexport async function run() { ${statements} }`;
}
