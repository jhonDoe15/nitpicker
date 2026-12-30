import path from 'node:path';
import { expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { mayImplementContract } from './implementing-class.mts';

const root = scratchTrees('nitpicker-implementing-class-')({
  'node_modules/runner/package.json': '{"name":"runner","types":"index.d.ts"}',
  'node_modules/runner/index.d.ts': 'export interface Sequencer { sort(): void; }',
  'src/port.ts': 'export interface Sequencer { sort(): void; }',
});

function mayImplement(text: string): boolean {
  return mayImplementContract({ fileName: path.join(root, 'src/a.ts'), text, options: {} });
}

it.each([
  "import { Sequencer } from './port'; class Own implements Sequencer { sort() {} }",
  "import { Sequencer } from 'runner'; interface Port {} class Own implements Sequencer, Port {}",
  "import * as port from './port'; class Own implements port.Sequencer { sort() {} }",
  'export interface Port { run(): void } export class Own implements Port { run() {} }',
])('may implement an interface of the project: %s', (text) => {
  expect(mayImplement(text)).toBe(true);
});

it.each([
  "import { type Sequencer as S } from 'runner'; class Own implements S { sort() {} }",
  "import type * as runner from 'runner'; class Own implements runner.Sequencer { sort() {} }",
  "const code = 'class Own implements Port {}';",
])('does not when the interface is installed or the class is a text: %s', (text) => {
  expect(mayImplement(text)).toBe(false);
});
