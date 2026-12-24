import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-collected-stream-rows.mts';
import { typedTsProject } from '../../test-support/projects/typed-ts-project.mts';

const tester = typescriptRuleTester();
const filename = '/repo/src/main/features/thumbnails/adapters/thumbnail-jobs.ts';

const collected = (name: string) => ({ messageId: 'collectedStream', data: { name } });

tester.run('no-collected-stream-rows', rule, {
  valid: [
    'async function f(cursor) { let paths = []; for await (const row of cursor) { paths = [...paths, row.path]; } return paths; }',
    'async function f(repo) { const page = []; for await (const a of repo.streamAssets()) { page.push(a); if (page.length >= 10) break; } return page; }',
    'async function f(repo) { const page = []; for await (const a of repo.streamAssets()) { page.push(a); if (page.length >= 10) return page; } return page; }',
    'async function f(repo) { const batch = []; for await (const a of repo.streamAssets()) { batch.push(a); if (batch.length >= 500) { await queue(batch.splice(0)); } } await queue(batch); }',
    'async function f(repo) { let batch = []; for await (const a of repo.streamAssets()) { batch.push(a); if (batch.length >= 500) { await queue(batch); batch = []; } } await queue(batch); }',
    'async function f(repo) { const batch = []; for await (const a of repo.streamAssets()) { batch.push(a); if (batch.length >= 500) { await queue(batch); batch.length = 0; } } await queue(batch); }',
    'async function f(repo) { for await (const a of repo.streamAssets()) { await queue([a]); } }',
    'async function f(repo) { const seen = []; for await (const a of repo.streamAssets()) { seen.push(a); } }',
    'async function f(request) { const chunks = []; for await (const chunk of request) { chunks.push(chunk); } return Buffer.concat(chunks); }',
    'async function f(lines) { const parts = []; for await (const line of lines) { parts.push(line); } return parts.join("\\n"); }',
    'async function f(ids) { const out = []; for await (const row of ids.map(load)) { out.push(row); } return out; }',
    'async function f() { const out = []; for await (const row of [a(), b()]) { out.push(row); } return out; }',
    'async function f(ids) { const pending = Promise.all(ids.map(load)); const out = []; for await (const row of pending) { out.push(row); } return out; }',
    'async function f(repo) { const out = []; for (const a of repo.list()) { out.push(a); } return out; }',
    'async function f(repo) { for await (const a of repo.streamAssets()) { const local = []; local.push(a); use(local); } }',
    'async function f(repo) { const out = []; for await (const a of repo.streamAssets()) { a.children.forEach((c) => out.push(c)); } return out; }',
  ].map((code) => ({ filename, code })),
  invalid: [
    {
      code: 'async function f(repo) { const all = []; for await (const a of repo.streamAssets()) { for (const t of a.tags) { if (t) break; } all.push(a); } return all; }',
      errors: [collected('all')],
    },
    {
      code: 'async function f(repo) { const jobs = []; for await (const asset of repo.streamAssets()) { jobs.push({ id: asset.id }); } await queue(jobs); }',
      errors: [collected('jobs')],
    },
    {
      code: 'async function f(walk) { const files: string[] = []; for await (const entry of walk(root)) { if (entry.isFile()) { files.push(entry.path); } } return files.length; }',
      errors: [collected('files')],
    },
  ].map((test) => ({ filename, ...test })),
});

const loop = (before: string, body: string, after: string, source = 'repo.streamAssets()') =>
  `async function f(repo) { ${before} for await (const a of ${source}) { ${body} } ${after} }`;

tester.run('no-collected-stream-rows with arrays it cannot prove are collected', rule, {
  valid: [
    loop('let all;', 'all.push(a);', 'return all;'),
    loop('const all = [];', 'all.push(a); [all] = next(a);', 'return all;'),
    loop('let all = [];', 'all.push(a); all = [a];', 'return all;'),
    loop('let all = [];', 'all.push(a); all = [...other, a];', 'return all;'),
    loop('const all = [];', 'all.push(a);', 'return all;', 'repo.ids[0].map(load)'),
    loop('const all = []; const ids = [1];', 'all.push(a);', 'return all;', '(ids as number[])'),
    loop('const all = []; let ids = [1];', 'all.push(a);', 'return all;', '(await ids)'),
  ].map((code) => ({ filename, code })),
  invalid: [
    loop('const all = [];', 'all.push(a); all[0]();', 'return all;'),
    loop('const all = [];', 'all.push(a);', 'all[method](); return all;'),
    loop('const all = []; let x = y; let y = x;', 'all.push(a);', 'return all;', 'x'),
    loop('const all = []; let source;', 'all.push(a);', 'return all;', 'source'),
    loop('const all = [];', 'all.push(a);', 'return all;', 'repo[kind](10)'),
    loop('const all = [];', 'all.push(a);', 'all[0](); return all;'),
  ].map((code) => ({ filename, code, errors: [collected('all')] })),
});

const project = typedTsProject('nitpicker-collected-rows-');
const typedCode = (parameter: string) =>
  `export async function f(rows: ${parameter}) { const all: number[] = []; for await (const a of rows) { all.push(a); } return all; }`;

project.tester.run('no-collected-stream-rows with types', rule, {
  valid: ['number[]', '[number, number]'].map((type) => ({
    filename: project.write(typedCode(type), 'ts'),
    code: typedCode(type),
  })),
  invalid: [
    {
      filename: project.write(typedCode('AsyncIterable<number>'), 'ts'),
      code: typedCode('AsyncIterable<number>'),
      errors: [collected('all')],
    },
  ],
});
