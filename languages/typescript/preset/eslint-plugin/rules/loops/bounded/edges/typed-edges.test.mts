import { rule as ioInLoop } from '../../no-io-in-loop.mts';
import { IO_PACKAGES } from '../../../../test-support/projects/io-packages.mts';
import { typedIoProject } from '../../../../test-support/projects/typed-io-project.mts';

const STORE = [
  "import type { Repository } from 'typeorm';",
  'export type Jobs = Repository<{ id: string }>;',
  'export function chunkText(text: string): string[] {',
  '  return [text];',
  '}',
  'export function chunkAny(text: string): any {',
  '  return [text];',
  '}',
  'export function chunkPages(size: number): { size: number; tags: string[] }[] {',
  '  return [{ size, tags: [] }];',
  '}',
  'export async function claimNext(jobs: Jobs) {',
  '  const [job] = await jobs.find({ take: 1 });',
  '  return job;',
  '}',
].join('\n');

const { tester, typed } = typedIoProject('bounded-edges', STORE, {}, IO_PACKAGES);

const HEADER = [
  "import { chunkAny, chunkPages, chunkText, claimNext, type Jobs } from './store';",
  'declare const jobs: Jobs;',
  'declare const text: string;',
  'declare const ids: string[];',
  'declare const signal: AbortSignal;',
  '',
].join('\n');

const SILENT = [
  [
    'the type of the part is not known',
    'for (const chunk of chunkAny(text)) { await jobs.findBy({ id: chunk }); }',
  ],
  [
    'the part is an object and the query takes its list',
    'for (const chunk of chunkPages(500)) { await jobs.findBy(chunk.tags); }',
  ],
  [
    'a value made of the slice is kept in a variable',
    'for (let i = 0; i < ids.length; i += 500) { const part = ids.slice(i, i + 500); const known = part.map((id) => id.trim()); await jobs.findBy(known); }',
  ],
  [
    'the slice moves along the list of one item',
    'for (const page of chunkPages(5)) { const end = page.tags.length; await jobs.findBy(page.tags.slice(end - 5, end)); }',
  ],
  [
    'the worker works on the task it claimed',
    'while (!signal.aborted) { const job = await claimNext(jobs); await jobs.findBy({ id: job.id }); }',
  ],
];
const REPORTED = [
  [
    'the part is one piece of a text',
    'for (const chunk of chunkText(text)) { await jobs.findBy({ id: chunk }); }',
  ],
  [
    'the callback gets one piece of a text',
    'await Promise.all(chunkText(text).map(async (chunk) => { await jobs.findBy({ id: chunk }); }));',
    'concurrentQuery',
  ],
  [
    'the query takes one value of the part',
    'for (const chunk of chunkPages(500)) { await jobs.findBy({ size: chunk.size }); }',
  ],
  [
    'a single value is made of the slice',
    'for (let i = 0; i < ids.length; i += 500) { const part = ids.slice(i, i + 500); const code = String(part); await jobs.findBy({ id: code }); }',
  ],
];

function cased([name = '', statements = '']: readonly string[]) {
  return { name, ...typed(`${HEADER}export async function run() { ${statements} }`) };
}

tester.run('no-io-in-loop asks the types what a part is', ioInLoop, {
  valid: SILENT.map(cased),
  invalid: REPORTED.map((row) => ({ ...cased(row), errors: [{ messageId: row[2] ?? 'query' }] })),
});
