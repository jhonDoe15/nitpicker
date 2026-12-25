import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../../unbounded-fan-out.mts';

const unbounded = { messageId: 'unbounded' };

function upload(before: string, list = 'parts'): string {
  return [
    'export async function upload(parts: string[], options: Options) {',
    `  ${before}`,
    `  await Promise.all(${list}.map((part) => fetch(part)));`,
    '}',
  ].join('\n');
}

function parameter(type: string, declarations = ''): string {
  return [
    declarations,
    `export const load = (pair: ${type}) => Promise.all(pair.map((url) => fetch(url)));`,
  ].join('\n');
}

function batched(size: string): string {
  return [
    `for (const part of chunk(ids, ${size})) {`,
    '  await Promise.all(part.map((id) => fetch(id)));',
    '}',
  ].join('\n');
}

function collected(body: readonly string[], head = 'for (const url of urls)'): string {
  return ['let pending = [];', `${head} {`, ...body, '}', 'await Promise.all(pending);'].join('\n');
}

const PUSH = 'pending.push(fetch(url));';
const WAIT = 'await Promise.all(pending);';
const EMPTY = 'pending = [];';
const FLUSH = `${WAIT} ${EMPTY}`;
const INDEXED = 'for (let i = 0; i < urls.length; i++)';
const PUSH_AT = 'pending.push(fetch(urls[i]));';

const SILENT = [
  parameter('[string, string]'),
  parameter('readonly [string, string?]'),
  parameter('Pair', 'type Pair = [string, string];'),
  upload("if (parts.length > 16) throw new Error('too many');"),
  upload('if (!parts || parts.length >= MOST) { return; }'),
  upload('if (16 < parts.length) return;', 'parts.filter(Boolean)'),
  upload('if (parts.length > options.most) return;\n  log(parts);'),
  upload('if (parts.length > 100) return;'),
  upload('if (parts.length > 10 * 10) return;'),
  upload('if (parts.length >= 101) return;'),
  upload('if (this.parts.length > 16) return;', 'this.parts'),
  upload('if (options.items.length > 16) return;\n  options.name = await load();', 'options.items'),
  batched('options.size'),
  batched('this.settings.size'),
  collected([PUSH, 'if (pending.length < 8) continue;', WAIT, EMPTY]),
  collected([PUSH, 'if (pending.length % 8 !== 0) continue;', WAIT, EMPTY]),
  collected([PUSH, 'if (8 > pending.length) { continue; }', WAIT, EMPTY]),
  collected([PUSH_AT, `if (i % 8 === 7) { ${FLUSH} }`], INDEXED),
  collected([PUSH_AT, `if ((i + 1) % 8 === 0) { ${FLUSH} }`], INDEXED),
  collected([PUSH_AT, 'if (i % 8 !== 7) continue;', WAIT, EMPTY], INDEXED),
  collected(['count += 1;', PUSH, `if (count % 8 === 0) { ${FLUSH} }`]),
];

const REPORTED_ONCE = [
  parameter('[string, ...string[]]'),
  parameter('string[]'),
  upload('if (parts.length > 16) log(parts);'),
  upload('if (parts.length > 101) return;'),
  upload('if (parts.length > 16) { return; } else { parts.push(...options.more); }'),
  upload('if (parts.length >= 10 * 1000) return;'),
  upload('if (102 <= parts.length) return;'),
  upload('const most = 500;\n  if (parts.length > most) return;'),
  upload('if (parts.length === 0) return;'),
  upload('if (parts.length < 2) return;'),
  upload('if (parts.length > others.length) return;'),
  upload('if (parts.length > 16 && strict) return;'),
  upload('if (others.length > 16) return;'),
  upload('if (parts.length > 16) return;\n  parts.push(...others);'),
  upload('if (parts.length > 16) return;\n  parts = others;'),
  upload('const check = () => { if (parts.length > 16) return; };'),
  batched('ids.size'),
  [
    'export async function upload(parts: string[], groups: string[][]) {',
    '  if (parts.length > 16) return;',
    '  for (const parts of groups) {',
    '    await Promise.all(parts.map((part) => fetch(part)));',
    '  }',
    '}',
  ].join('\n'),
  upload('if (parts.length > 16) return;\n  ({ parts } = await load());'),
  upload('if (options.items.length > 16) return;\n  options = await load();', 'options.items'),
  upload(
    'if (options.items.length > 16) return;\n  options.items = await load();',
    'options.items',
  ),
];

const REPORTED_TWICE = [
  collected(['count += url.size;', PUSH, `if (count % 8 === 0) { ${FLUSH} }`]),
  collected([PUSH, `if (urls.length % 8 === 7) { ${FLUSH} }`]),
  collected([PUSH, 'if (done) continue;', WAIT, EMPTY]),
  collected([PUSH_AT, `if ((i - 1) % 8 === 0) { ${FLUSH} }`], INDEXED),
  collected([PUSH, 'if (pending.length < 8) log(url);', WAIT.slice(6), EMPTY]),
  collected([PUSH, 'if (pending.length > 8) continue;', WAIT, EMPTY]),
  collected([PUSH, 'if (pending.length < 8) continue;', WAIT]),
  collected([PUSH, `if (url.id % 8 === 7) { ${FLUSH} }`]),
  collected([PUSH_AT, 'if (i % 8 === 7) continue;', WAIT, EMPTY], INDEXED),
];

const REGIONS = [
  "export const REGIONS = ['eu', 'us', 'ap'] as const;",
  "export const BY_NAME = { eu: 'a.test', us: 'b.test' };",
  'export enum Region { Eu, Us }',
  'export const found = await list();',
  'export const grown: string[] = [];',
  'let registry = {};',
  'export const keys = Object.keys(registry);',
  'let extra: string[] = [];',
  "export const spread = ['a', ...extra];",
  'export const FEW = 4 * 4;',
  'export const MANY = 100 * 100;',
  'const base = 100;',
  'export const SCALED = base * 100;',
  'export const FIXED = 500 as const;',
].join('\n');

const ROOT = mkdtempSync(path.join(tmpdir(), 'nitpicker-short-lists-'));
writeFileSync(path.join(ROOT, 'regions.ts'), REGIONS);
const IMPORTING = path.join(ROOT, 'main.ts');

function capped(most: string): string {
  return [
    `import { ${most} } from './regions';`,
    'export async function upload(parts: string[]) {',
    `  if (parts.length > ${most}) return;`,
    '  await Promise.all(parts.map((part) => fetch(part)));',
    '}',
  ].join('\n');
}

function imported(statement: string, list: string): string {
  return `${statement}\nawait Promise.all(${list}.map((region) => fetch(region)));`;
}

const tester = typescriptRuleTester();

afterAll(() => {
  rmSync(ROOT, { recursive: true, force: true });
});

tester.run('unbounded-fan-out short lists', rule, {
  valid: SILENT,
  invalid: [
    ...REPORTED_ONCE.map((code) => ({ code, errors: [unbounded] })),
    ...REPORTED_TWICE.map((code) => ({ code, errors: [unbounded, unbounded] })),
  ],
});

tester.run('unbounded-fan-out imported lists', rule, {
  valid: [
    imported("import { REGIONS } from './regions';", 'REGIONS'),
    imported("import * as all from './regions';", 'all.REGIONS'),
    imported("import { BY_NAME } from './regions';", 'Object.values(BY_NAME)'),
    imported("import { Region } from './regions';", 'Object.values(Region)'),
    capped('FEW'),
    capped('SCALED'),
  ].map((code) => ({ code, filename: IMPORTING })),
  invalid: [
    { code: capped('MANY'), filename: IMPORTING, errors: [unbounded] },
    { code: capped('FIXED'), filename: IMPORTING, errors: [unbounded] },
    ...[
      imported("import { found } from './regions';", 'found'),
      imported("import { grown } from './regions';", 'grown'),
      imported("import { keys } from './regions';", 'keys'),
      imported("import { spread } from './regions';", 'spread'),
    ].map((code) => ({ code, filename: IMPORTING, errors: [unbounded] })),
  ],
});
