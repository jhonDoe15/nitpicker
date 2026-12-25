import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll } from 'vitest';
import { typescriptRuleTester } from '../../../../../test-support/rule-tester.mts';
import { rule as spreadRule } from '../../../no-accumulating-spread.mts';
import { rule } from '../../no-costly-collection-form.mts';

const folder = mkdtempSync(path.join(tmpdir(), 'nitpicker-passed-lists-'));
const filename = path.join(folder, 'orders.ts');

writeFileSync(
  path.join(folder, 'pages.ts'),
  [
    "export const PAGES = [{ id: 'a', tags: ['x'] }, { id: 'b', tags: ['y'] }];",
    "const BASE = { one: [{ id: 'a' }], two: [{ id: 'b' }] };",
    'export const NAMED = BASE.one;',
    'export const { two: TWO } = BASE;',
    'export const EACH = Object.values(BASE).map((pages) => pages);',
    "export const GROWN = [{ id: 'a' }];",
    "export const FILLED = { list: [{ id: 'a' }] };",
    "FILLED.list.push({ id: 'b' });",
    "GROWN.push({ id: 'a' });",
    'export const LOADED = readPages();',
    'export let SWAPPED = [{ id: 1 }];',
    'export type Pair = { files: [File, File]; rest: [File, ...File[]]; all: File[] };',
    'export interface Shape { files: readonly [File, File] }',
  ].join('\n'),
);
afterAll(() => {
  rmSync(folder, { recursive: true });
});

const FILES = '{ files }';

function filtered(list: string, before = ''): string {
  return `${before}\nexport function read(rows: Row[]) { return ${list}.map(({ id }) => rows.filter((row) => row.id === id)); }`;
}

function handed(calls: string, body = 'pairs'): string {
  return [
    `function has(rows: Row[], pairs: [string, number][]) { return ${body}.every(([id]) => rows.some((row) => row.id === id)); }`,
    calls,
  ].join('\n');
}

function typed(parameter: string, declarations = '', list = 'files'): string {
  return `${declarations}\nexport function read(${parameter}, rows: Row[]) { return ${list}.map((file) => rows.filter((row) => row.id === file.id)); }`;
}

function doubled(steps: number): string {
  const names = Array.from({ length: steps }, (_, index) => `f${String(index)}`);
  const hops = names.map(
    (name, index) =>
      `function ${name}(list: number[]) { ${names[index + 1] ?? 'last'}(list); ${names[index + 1] ?? 'last'}(list); }`,
  );
  return [
    'function last(list: number[]) { return list.map((id) => all.filter((row) => row.id === id)); }',
    ...hops,
    'f0([1]);',
    'const all = read();',
  ].join('\n');
}

const TABLE = "const TABLE = { one: { pairs: [['a', 1]] }, two: { pairs: [['b', 1], ['c', 2]] } };";
const PAIR = "import type { Pair } from './pages';";

const STORE = 'const STORE = { rows: loadAll() };';
const GROUPS = "const GROUPS = [{ pairs: [['a', 1]] }];";
const EACH_GROUP = 'for (const group of GROUPS) { has(all, group.pairs); }';
const FEW = "const few = [['a', 1]];";

function looked(list: string, before = ''): string {
  return `${before}\nexport function find(ids: string[], all: Row[]) { const held = { rows: all }; return ids.map((id) => ${list}.some((row) => row.id === id)); }`;
}

function callers(count: number): string {
  return handed(`${FEW}\n${'has(all, few);\n'.repeat(count)}`);
}

const SILENT = [
  looked('SHORT.rows', "const SHORT = { rows: [{ id: 'a' }] };"),
  looked('(SHORT.rows ?? [])', "const SHORT = { rows: [{ id: 'a' }] };"),
  callers(150),
  handed(`${GROUPS}\n${EACH_GROUP}\nGROUPS.forEach((group) => { log(group.pairs.length); });`),
  handed(`${FEW}\nhas(all, few);\nfunction show(list: Pair[]) { log(list); }\nshow(few);`),
  doubled(40),
  filtered('PAGES', "import { PAGES } from './pages';"),
  filtered('NAMED', "import { NAMED } from './pages';"),
  filtered('EACH', "import { EACH } from './pages';"),
  filtered('pages', "import { PAGES } from './pages';\nconst pages: readonly Page[] = PAGES;"),
  filtered('pages.PAGES', "import * as pages from './pages';"),
  handed("export const found = has(all, [['a', 1]]);"),
  handed(`${TABLE}\nexport const found = has(all, TABLE.one.pairs) || has(all, TABLE.two.pairs);`),
  handed(
    `${TABLE}\nexport const found = (name: string, rows: Row[]) => has(rows, TABLE[name].pairs);`,
  ),
  handed(
    `${TABLE}\nexport function found(name: string, rows: Row[]) { const member = TABLE[name]; return member.skips(name) || has(rows, member.pairs); }`,
  ),
  handed(
    `${TABLE}\nfunction some(kind: Kind, rows: Row[]) { return has(rows, kind.pairs); }\nfor (const kind of Object.values(TABLE)) { some(kind, all); }`,
  ),
  handed(
    `${TABLE}\nfunction some({ pairs }: Kind, rows: Row[]) { return has(rows, pairs); }\nexport const found = some(TABLE.one, all);`,
  ),
  handed(
    "export const found = [{ pairs: [['a', 1]] }].map(({ pairs }) => has(all, pairs));",
    'pairs.toReversed()',
  ),
  handed("export const found = (is: boolean) => has(all, is ? [['a', 1]] : [['b', 1]]);"),
  typed('files: [File, File]'),
  typed('files: [File, File] = none'),
  typed('files: [[File, File], [File]]', '', 'files[0]'),
  typed('files: ReadonlyArray<[File, File]>', '', 'files[0]'),
  typed('files: [File, File]', '', 'files.entries()'),
  typed(`${FILES}: Pair`, PAIR),
  typed('pair: Pair', PAIR, 'pair.files'),
  typed('shape: Readonly<Shape>', "import type { Shape } from './pages';", 'shape.files'),
  typed(`${FILES}: { files: [File] | [File, File] }`),
  typed(
    'fn: TSESTree.Fn',
    "import type { TSESTree } from '@typescript-eslint/utils';",
    'fn.params',
  ),
];

const REPORTED = [
  callers(250),
  looked('STORE.rows', STORE),
  looked('(STORE.rows ?? [])', STORE),
  looked('Object.values(STORE.rows)', STORE),
  looked('held.rows'),
  looked('group.rows', `${STORE}\nconst [group] = [STORE];`),
  typed("files: { 'a-b': [File, File]; [key: string]: unknown }", '', 'Object.entries(files)'),
  filtered('pages.PAGES', "import * as pages from './pages';\npages.PAGES.push(more);"),
  handed(`${GROUPS}\n${EACH_GROUP}\nfor (const group of GROUPS) { group.pairs.push(more); }`),
  handed(`${GROUPS}\n${EACH_GROUP}\nlet last;\nfor (last of GROUPS) { last.pairs.push(more); }`),
  handed(`${GROUPS}\n${EACH_GROUP}\nGROUPS.forEach((group) => { group.pairs = more; });`),
  handed(`${GROUPS}\n${EACH_GROUP}\nGROUPS.find(isFirst).pairs.push(more);`),
  handed(`${GROUPS}\n${EACH_GROUP}\nconst [{ pairs }] = GROUPS;\npairs.push(more);`),
  handed(
    `${GROUPS}\n${EACH_GROUP}\nfor (const [, { pairs: [...own] }] of GROUPS.entries()) { own.push(more); }`,
  ),
  handed(`${FEW}\nhas(all, few);\nfunction fill(list: Pair[]) { list.push(more); }\nfill(few);`),
  handed(
    `${FEW}\nhas(all, few);\nconst fill = (at: number, list = []) => { list.push(more); };\nfill(0, few);`,
  ),
  filtered('GROWN', "import { GROWN } from './pages';"),
  filtered('FILLED.list', "import { FILLED } from './pages';"),
  filtered('LOADED', "import { LOADED } from './pages';"),
  filtered('SWAPPED', "import { SWAPPED } from './pages';"),
  filtered('PAGES', "import { PAGES } from './missing';"),
  handed("export const found = has(all, [['a', 1]]) || has(all, load());"),
  handed("export const found = has(all, [['a', 1]]);\nrun(has);"),
  handed("export const found = has(...both, [['a', 1]]);"),
  handed('export const found = has(all);'),
  handed("export const found = has(all, [['a', 1], ...more]);"),
  `${handed("has(all, [['a', 1]]);")}\nexport { has };`,
  handed("has(all, [['a', 1]]);", '(pairs.push(all[0]), pairs)'),
  doubled(40).replace('[1]', 'load()'),
  `export ${handed("has(all, [['a', 1]]);")}`,
  handed(
    `${TABLE}\nexport function found(name: string, rows: Row[]) { const member = TABLE[name]; member.pairs.push(more); return has(rows, member.pairs); }`,
  ),
  handed(`${TABLE}\nTABLE.one.pairs.push(more);\nexport const found = has(all, TABLE.one.pairs);`),
  handed(`const TABLE = { ...base, one: { pairs: [['a', 1]] } };\nhas(all, TABLE.one.pairs);`),
  handed(`${TABLE}\nhas(all, TABLE.three.pairs);`),
  handed('has(all, load().pairs);'),
  typed('files: [File, ...File[]]'),
  typed('files: null'),
  typed('files: undefined | null'),
  typed('files: keyof File'),
  typed('files: Map<string, File>'),
  typed('[files]: [File[]]'),
  typed('{ ...files }: Pair', PAIR),
  typed('shape: Shape', "import type { Shape } from './pages';", 'shape.other'),
  typed('kind: Kind', 'enum Kind { One }', 'kind.params'),
  typed('kind: Kind', "import type { Kind } from './missing';", 'kind.params'),
  handed("const run = ({ pairs = load() }: Kind) => has(all, pairs);\nrun({ pairs: [['a', 1]] });"),
  handed("function run(pairs = load()) { return has(all, pairs); }\nrun([['a', 1]]);"),
  handed("let pairs = [['a', 1]];\nhas(all, pairs = load());"),
  handed("const TABLE = { [name]: { pairs: [['a', 1]] } };\nhas(all, TABLE[name].pairs);"),
  handed('has(all, Object.values(TABLE));', 'pairs'),
  handed('has(all, Object.keys(rows));', 'pairs'),
  typed('files: File[]'),
  typed('files: File[]', '', 'files.entries()'),
  typed('pair: Pair', PAIR, 'pair.rest'),
  typed('pair: Pair', PAIR, 'pair.all'),
  typed(`${FILES}: { files: [File] | File[] }`),
  typed('request: Request', "import type { Request } from 'express';", 'request.params'),
  typed(
    'fn: TSESTree.Block',
    "import type { TSESTree } from '@typescript-eslint/utils';",
    'fn.body',
  ),
];

typescriptRuleTester().run('no-costly-collection-form on lists from elsewhere', rule, {
  valid: SILENT.map((code) => ({ code, filename })),
  invalid: REPORTED.map((code) => ({
    code,
    filename,
    errors: [{ messageId: /\.some\(/u.test(code) ? 'lookupInLoop' : 'groupInLoop' }],
  })),
});

function climbed(list: string): string {
  return `export function keysOf(node: Node) { const nodes = ${list}; let keys = []; for (const parent of nodes.slice(1)) { keys = step(keys, parent); } return keys; }\nfunction step(keys: string[], parent: Node) { return [parent.name, ...keys]; }`;
}

typescriptRuleTester().run('no-accumulating-spread on a climb to the parents', spreadRule, {
  valid: [
    climbed('chainOf(node, (each) => each.parent)'),
    climbed('climb(node, (each) => (each.isRoot ? undefined : each.parent))'),
  ].map((code) => ({ code, filename })),
  invalid: [
    climbed('map(rows, (each) => each.parent)'),
    climbed('rows.map((each) => each.parent)'),
    climbed('chainOf(node, (each) => each.next)'),
    climbed('chainOf(node)'),
    climbed('chainOf(node, () => holder().parent)'),
  ].map((code) => ({ code, filename, errors: [{ messageId: 'loopArray' }] })),
});
