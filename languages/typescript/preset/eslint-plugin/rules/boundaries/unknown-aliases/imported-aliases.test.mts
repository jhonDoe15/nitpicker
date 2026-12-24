import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { typedTsProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule } from '../no-unknown-in-domain.mts';

const TYPES = [
  'export type Raw = unknown;',
  'export type Chain = Raw;',
  'export type Failure = { readonly cause: unknown };',
  'export type Plain = string;',
  'export type Box<T> = unknown;',
  'export type Broken = Missing;',
  'export type Nested = { readonly items: readonly Plain[]; readonly cause: Box<string> };',
  'export class Thing {}',
  'export type Generic = <T extends string>(value: T) => T;',
].join('\n');

const { tester, write } = typedTsProject('nitpicker-unknown-aliases-', {
  typeScriptOnly: true,
  prepare: (root) => {
    writeFileSync(path.join(root, 'src/types.ts'), `${TYPES}\n`);
  },
});

function use(name: string) {
  const code = `import type { ${name} } from './types'; export function f(value: ${name}) { return value; }`;
  return { filename: write(code, 'ts'), code };
}

function annotated(code: string) {
  return { filename: write(code, 'ts'), code };
}

const QUALIFIED = "import type * as types from './types'; export function f(value: ";

tester.run('no-unknown-in-domain through imported aliases', rule, {
  valid: [
    ...['Plain', 'Failure', 'Box', 'Broken', 'Nested', 'Thing', 'Generic'].map(use),
    annotated(`${QUALIFIED}types.Plain) { return value; }`),
  ],
  invalid: [
    ...['Raw', 'Chain'].map(use),
    annotated(`${QUALIFIED}types.Raw) { return value; }`),
    annotated(
      "import type { Raw } from './types'; type Local = readonly Raw[]; export function f(value: Local) {}",
    ),
  ].map((testCase) => ({ ...testCase, errors: [{ messageId: 'unknownType' }] })),
});
