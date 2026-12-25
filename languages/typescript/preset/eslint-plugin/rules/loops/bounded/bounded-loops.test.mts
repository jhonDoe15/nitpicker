import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { IO_PACKAGES } from '../../../test-support/projects/io-packages.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const KNEX = [
  'export interface QueryBuilder extends Promise<any[]> {',
  '  select(...columns: string[]): QueryBuilder;',
  '  where(condition: object): QueryBuilder;',
  '  whereIn(column: string, values: readonly unknown[]): QueryBuilder;',
  '  orderBy(column: string): QueryBuilder;',
  '  insert(rows: object | object[]): QueryBuilder;',
  '  onConflict(column: string): QueryBuilder;',
  '  ignore(): QueryBuilder;',
  '  transacting(trx: Knex): QueryBuilder;',
  '  del(): QueryBuilder;',
  '}',
  'export interface Knex {',
  '  (table: string): QueryBuilder;',
  '  transaction<T>(work: (trx: Knex) => Promise<T>): Promise<T>;',
  '}',
  'declare function knex(config: object): Knex;',
  'export default knex;',
].join('\n');

const STORE = [
  "import type { Knex } from 'knex';",
  'export function chunkArray(rows: any[], size: number): any {',
  '  return size > 0 ? [rows] : rows;',
  '}',
  'export async function claimNext(db: Knex) {',
  "  return db('tasks').where({ claimed: false }).select('id');",
  '}',
].join('\n');

const { tester, typed } = typedIoProject(
  'bounded-loops',
  STORE,
  {},
  { ...IO_PACKAGES, knex: KNEX },
);

const HEADER = [
  "import type { Knex } from 'knex';",
  "import type { PrismaClient } from '@prisma/client';",
  "import type { Repository } from 'typeorm';",
  "import { chunkArray, claimNext } from './store';",
  'declare const db: Knex;',
  'declare const prisma: PrismaClient;',
  'declare const users: Repository<{ id: string }>;',
  'declare const ids: string[];',
  'declare const rows: { id: string }[];',
  'declare const size: number;',
  'declare const signal: AbortSignal;',
  'declare function use(value: unknown): void;',
  '',
].join('\n');

function body(statements: string) {
  return typed(`${HEADER}export async function run() { ${statements} }`);
}

function silent(name: string, statements: string) {
  return { name, ...body(statements) };
}

function reported(name: string, statements: string, messageId = 'query') {
  return { name, ...body(statements), errors: [{ messageId }] };
}

tester.run('no-io-in-loop leaves a loop over chunks alone', ioInLoop, {
  valid: [
    silent(
      'the chunk goes into an early step of the query',
      "for (const part of chunkArray(rows, 500)) { await db('users').insert(part).onConflict('id').ignore(); }",
    ),
    silent(
      'a slice goes into an early step of the query',
      "for (let i = 0; i < rows.length; i += size) { await db('users').insert(rows.slice(i, i + size)).transacting(db); }",
    ),
    silent(
      'a slice goes into the values of a query builder',
      "for (let i = 0; i < ids.length; i += 500) { await users.createQueryBuilder('user').where('user.id IN (:...ids)', { ids: ids.slice(i, i + 500) }).getMany(); }",
    ),
    silent(
      'a slice kept in a variable goes into an early step',
      "for (let i = 0; i < ids.length; i += size) { const part = ids.slice(i, i + size); await db('users').whereIn('id', part).del(); }",
    ),
    silent(
      'the chunks are kept in a variable with a name of its own',
      "const list = chunkArray(ids, 500); for (const some of list) { await db('users').whereIn('id', some); }",
    ),
    silent(
      'the chunks in a variable are mapped in a transaction',
      "const list = chunkArray(ids, 500); await db.transaction(async (trx) => { await Promise.all(list.map(async (some: any) => { await trx('users').whereIn('id', some).del(); })); });",
    ),
  ],
  invalid: [
    reported(
      'the loop walks chunks, but the query takes one fixed id',
      "for (const part of chunkArray(rows, 500)) { use(part); await db('users').where({ id: ids[0] }).select('id'); }",
    ),
    reported(
      'the variable holds a plain copy, not chunks',
      "const list = ids.slice(1); for (const some of list) { await db('users').where({ id: some }).del(); }",
    ),
    reported(
      'the slice is taken of the text of one item',
      "for (const id of ids) { await db('users').where({ id: id.slice(0, 8) }).orderBy('id').del(); }",
    ),
    reported(
      'the item of a chunk is queried on its own',
      "const list = chunkArray(ids, 500); for (const some of list) { for (const id of some) { await db('users').where({ id }).del(); } }",
    ),
  ],
});

tester.run('no-io-in-loop leaves a walk over numbered pages alone', ioInLoop, {
  valid: [
    silent(
      'the page number has no test and an empty page ends the walk',
      'for (let page = 0; ; page += 1) { const found = await prisma.user.findMany({ skip: page * 500, take: 500 }); if (found.length === 0) return; use(found); }',
    ),
    silent(
      'the page number is raised with ++ and a short page ends the walk',
      'for (let page = 0; ; page++) { const found = await prisma.user.findMany({ skip: page * 500, take: 500 }); use(found); if (found.length < 500) break; }',
    ),
    silent(
      'a while loop raises the page number until a page is empty',
      'let page = 0; while (true) { const found = await prisma.user.findMany({ skip: page * 500, take: 500 }); if (!found.length) break; use(found); page += 1; }',
    ),
    silent(
      'the result of the page decides the next pass',
      'let page = 0; let more = true; while (more) { const found = await prisma.user.findMany({ skip: page * 500, take: 500 }); use(found); more = found.length === 500; page += 1; }',
    ),
  ],
  invalid: [
    reported(
      'the number picks one item of a list',
      'for (let i = 0; ; i += 1) { if (i === ids.length) return; await prisma.user.findUnique({ where: { id: ids[i] } }); }',
    ),
    reported(
      'the number is an id and every pass loads one row',
      'for (let id = 0; ; id += 1) { const found = await prisma.user.findUnique({ where: { id } }); if (found === null) return; use(found); }',
    ),
  ],
});

tester.run('no-io-in-loop leaves a worker loop alone', ioInLoop, {
  valid: [
    silent(
      'the loop runs until it is aborted and claims its own work',
      'while (!signal.aborted) { const task = await claimNext(db); use(task); }',
    ),
    silent(
      'the loop runs until it is aborted and queries directly',
      "while (!signal.aborted) { const task = await db('tasks').where({ claimed: false }).select('id'); use(task); }",
    ),
  ],
  invalid: [
    reported(
      'an abort check does not hide a query for each item',
      "for (const id of ids) { if (signal.aborted) return; await db('users').where({ id }).del(); }",
    ),
    reported(
      'the worker loop takes one item of a list on every pass',
      "while (!signal.aborted && ids.length > 0) { const id = ids.pop(); await db('users').where({ id }).del(); }",
    ),
  ],
});

const IMPORT_JOB = [
  'type Row = { id: string; email: string };',
  '',
  'export class ImportJob {',
  '  constructor(private readonly database: Knex) {}',
  '',
  '  async store(imported: Row[]): Promise<number> {',
  '    const parts = chunkArray(imported, 1000);',
  '    let stored = 0;',
  '    await this.database.transaction(async (trx) => {',
  '      for (const some of parts) {',
  "        await trx('users').insert(some).onConflict('id').ignore();",
  '        stored += some.length;',
  '      }',
  '      for (const row of imported) {',
  "        await trx('emails').insert({ user: row.id, email: row.email }).onConflict('id').ignore();",
  '      }',
  '    });',
  '    return stored;',
  '  }',
  '',
  '  async export(write: (rows: Row[]) => Promise<void>): Promise<void> {',
  '    for (let page = 0; ; page += 1) {',
  '      const found = await prisma.user.findMany({ skip: page * 1000, take: 1000 });',
  '      if (found.length === 0) return;',
  '      for (const row of found) {',
  '        use(await prisma.order.findMany({ where: { userId: row.id } }));',
  '      }',
  '      await write(found as Row[]);',
  '    }',
  '  }',
  '}',
].join('\n');

tester.run('no-io-in-loop in a job that mixes both kinds of loop', ioInLoop, {
  valid: [],
  invalid: [
    {
      name: 'only the queries per row are reported, not the parts and pages around them',
      ...typed(`${HEADER}${IMPORT_JOB}`),
      errors: [
        { messageId: 'query', line: HEADER.split('\n').length - 1 + 15 },
        { messageId: 'query', line: HEADER.split('\n').length - 1 + 26 },
      ],
    },
  ],
});
