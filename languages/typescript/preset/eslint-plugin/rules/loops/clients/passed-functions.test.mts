import { GENERIC_FORM } from '../advice/batch-forms.mts';
import { rule as ioInLoop } from '../no-io-in-loop.mts';
import { typedIoProject } from '../../../test-support/projects/typed-io-project.mts';

const STORE = [
  "import type { PrismaClient } from '@prisma/client';",
  'declare const prisma: PrismaClient;',
  'export async function load(id: string) {',
  '  return prisma.user.findUnique({ where: { id } });',
  '}',
  'export async function loadAll(part: string[]) {',
  '  return prisma.user.findMany({ where: { id: { in: part } } });',
  '}',
  'export async function loadPart(part: { ids: string[] }) {',
  '  return prisma.user.findMany({ where: { id: { in: part.ids } } });',
  '}',
  'export async function loadEither(id: string | number) {',
  '  return prisma.user.findUnique({ where: { id: String(id) } });',
  '}',
  'export async function loadFirst() {',
  '  return prisma.user.findUnique({ where: { id: "1" } });',
  '}',
  'export async function ask(id: string) {',
  '  return fetch(`https://users.test/${id}`);',
  '}',
].join('\n');
const HEADER = [
  "import * as users from './store';",
  "import { ask, load, loadAll, loadEither, loadFirst, loadPart } from './store';",
  'declare const ids: string[];',
  'declare const lists: string[][];',
  'declare const batches: { ids: string[] }[];',
  'declare const stream: { map(run: (id: string) => unknown): void };',
  'declare function chunkIds(size: number): { ids: string[] }[];',
  'declare function chunkText(text: string): string[];',
  'declare function use(value: unknown): void;',
].join('\n');
const USER_QUERY = 'which calls `prisma.user.findUnique()`';

const { tester, typed } = typedIoProject('passed-functions', STORE);

const SILENT = [
  ['a function that takes a list', 'use(await Promise.all(lists.map(loadAll)));'],
  ['a list named like parts', 'use(await Promise.all(batches.map(loadPart)));'],
  ['parts from a helper', 'use(await Promise.all(chunkIds(500).map(loadPart)));'],
  ['concurrent requests', 'use(await Promise.all(ids.map(ask)));'],
  ['a function given from outside', 'use(ids.map(given));'],
  ['something that is not a list', 'stream.map(load);'],
  ['a method that is not known to run it for each item', 'use(ids.concat(load.name));'],
  ['nothing passed', 'use(Reflect.apply(ids.map, ids, []));'],
];
const REPORTED = [
  ['flatMap', 'use(ids.flatMap(load));', 'query', `\`load()\`, ${USER_QUERY}`],
  [
    'a function of a module',
    'ids.forEach(users.load);',
    'query',
    `\`users.load()\`, ${USER_QUERY}`,
  ],
  ['a bound function', 'ids.forEach(load.bind(undefined));', 'query', `\`load()\`, ${USER_QUERY}`],
  [
    'promises collected first',
    'const all = ids.map(load); use(await Promise.all(all));',
    'concurrentQuery',
    `\`load()\`, ${USER_QUERY}`,
  ],
  [
    'pieces of a text',
    "use(await Promise.all(chunkText('a').map(load)));",
    'concurrentQuery',
    `\`load()\`, ${USER_QUERY}`,
  ],
  [
    'a function that takes one of two values',
    'ids.forEach(loadEither);',
    'query',
    `\`loadEither()\`, ${USER_QUERY}`,
  ],
  [
    'a function that takes nothing',
    'ids.forEach(loadFirst);',
    'query',
    `\`loadFirst()\`, ${USER_QUERY}`,
  ],
  ['a request', 'ids.forEach(ask);', 'request', '`ask()`, which calls `fetch()`'],
];

function cased([name = '', statement = '']: readonly string[]) {
  const run = `export async function run(given: (id: string) => Promise<unknown>) { ${statement} }`;
  return { name, ...typed(`${HEADER}\n${run}`) };
}

tester.run('no-io-in-loop with functions passed by name', ioInLoop, {
  valid: SILENT.map(cased),
  invalid: REPORTED.map((row) => ({
    ...cased(row),
    errors: [{ messageId: row[2] ?? 'query', data: { callee: row[3] ?? '', form: GENERIC_FORM } }],
  })),
});
