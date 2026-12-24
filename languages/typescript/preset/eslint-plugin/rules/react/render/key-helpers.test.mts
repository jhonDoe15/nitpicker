import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll } from 'vitest';
import { rule } from './react-no-random-key.mts';
import { createReactRuleTester } from '../test-support/tester.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-key-helpers-'));
mkdirSync(path.join(root, 'src/shared'), { recursive: true });
mkdirSync(path.join(root, 'src/ui'), { recursive: true });
writeFileSync(
  path.join(root, 'src/shared/ids.ts'),
  [
    "import { nanoid } from 'nanoid';",
    'export function genId(): string { return nanoid(); }',
    'export const timeId = (): string => `t-${String(Date.now())}`;',
    'export const stableId = (item: { id: string }): string => item.id;',
    'export function loggedId(item: { id: string }): string { track(Math.random()); return item.id; }',
    'function hidden(): number { return Math.random(); }',
    'export { hidden };',
  ].join('\n'),
);

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

const filename = path.join(root, 'src/ui/rows.tsx');

function row(prefix: string, key: string) {
  return `${prefix}\nexport function Rows({ items }) { return items.map((item) => <li key={${key}}>{item.name}</li>); }`;
}

const tester = createReactRuleTester();

tester.run('react-no-random-key through helpers', rule, {
  valid: [
    row("import { stableId } from '../shared/ids';", 'stableId(item)'),
    row("import { loggedId } from '../shared/ids';", 'loggedId(item)'),
    row("import { hidden } from '../shared/ids';", 'hidden()'),
    row("import { genId } from '../shared/missing';", 'genId()'),
    row("import { genId } from 'id-kit';", 'genId()'),
    row("import ids from '../shared/ids';", 'ids()'),
    row(
      'function makeKey() { return other(); } function other() { return Math.random(); }',
      'makeKey()',
    ),
    row('function makeKey(item) { track(Math.random()); return item.id; }', 'makeKey(item)'),
    row('function makeKey() { const next = () => Math.random(); return 1; }', 'makeKey()'),
  ].map((code) => ({ filename, code })),
  invalid: (
    [
      [row('function makeKey() { return Math.random(); }', 'makeKey()'), 'makeKey'],
      [
        row("import { nanoid } from 'nanoid'; const makeKey = () => `k-${nanoid()}`;", 'makeKey()'),
        'makeKey',
      ],
      [row("import { genId } from '../shared/ids';", 'genId()'), 'genId'],
      [row("import { timeId as next } from '../shared/ids';", 'next()'), 'next'],
      [row("import { genId } from '../shared/ids';", '`${item.id}-${genId()}`'), 'genId'],
      [
        "import { genId } from '../shared/ids';\nexport function Row() { const id = genId(); return <li key={id} />; }",
        'genId',
      ],
    ] satisfies [string, string][]
  ).map(([code, call]) => ({
    filename,
    code,
    errors: [{ messageId: 'randomKey', data: { call } }],
  })),
});

writeFileSync(
  path.join(root, 'src/shared/shapes.ts'),
  [
    "import uuid from 'uuid';",
    "import * as ids from 'nanoid';",
    "import './styles';",
    'export function viaDefault(): string { return uuid(); }',
    'export function viaNamespace(): string { return ids.nanoid(); }',
    'export function viaDate(): string { return String(new Date()); }',
    'export function fixedDate(): string { return String(new Date(0)); }',
    'export function viaMethod(): string { return this.make(); }',
    'export function declared(): string;',
    'export default function () { return Math.random(); }',
    'export const expressed = function (): number { return Math.random(); };',
    'export const [first, second] = pair;',
    'export const constant = 1;',
    'export class Ids {}',
    'export function nested(): number { return build(() => { return 1; }); }',
  ].join('\n'),
);
writeFileSync(
  path.join(root, 'src/shared/clock.ts'),
  'const Date = fake(); export function stamped(): string { return String(new Date()); }',
);

tester.run('react-no-random-key through other helper shapes', rule, {
  valid: [
    row("import { fixedDate } from '../shared/shapes';", 'fixedDate()'),
    row("import { viaMethod } from '../shared/shapes';", 'viaMethod()'),
    row("import { declared } from '../shared/shapes';", 'declared()'),
    row("import { nested } from '../shared/shapes';", 'nested()'),
    row("import { constant } from '../shared/shapes';", 'constant()'),
    row("import { stamped } from '../shared/clock';", 'stamped()'),
    row('declare function makeKey(): string;', 'makeKey()'),
    row('import ids = require("../shared/ids");', 'ids()'),
    row('', 'globalId'),
  ].map((code) => ({ filename, code })),
  invalid: ['viaDefault', 'viaNamespace', 'viaDate', 'expressed'].map((call) => ({
    filename,
    code: row(`import { ${call} } from '../shared/shapes';`, `${call}()`),
    errors: [{ messageId: 'randomKey', data: { call } }],
  })),
});

writeFileSync(
  path.join(root, 'src/shared/bare.ts'),
  'export function bare(): string { return String(new Date); }',
);

tester.run('react-no-random-key through a helper reading the clock without parentheses', rule, {
  valid: [],
  invalid: [
    {
      filename,
      code: row("import { bare } from '../shared/bare';", 'bare()'),
      errors: [{ messageId: 'randomKey', data: { call: 'bare' } }],
    },
  ],
});
