import { readFileSync } from 'node:fs';
import path from 'node:path';
import * as parser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { expect, it } from 'vitest';
import {
  temporaryRootMaker,
  writeFiles,
} from '../../../../../../../core/test-support/temporary-roots.mts';
import { ruleModule } from '../../../test-support/rule-tester.mts';
import { rule as errorCheck } from '../../tree-sitter/require-tree-sitter-error-check.mts';
import { rule as partialOutput } from '../../test-runtime/assertions/no-partial-output-assertion.mts';

const temporary = temporaryRootMaker('nitpicker-declared-');
const FIXTURES = path.resolve(
  import.meta.dirname,
  '../../../../../../../engine/tests/fixtures/typescript-misfires/declared',
);

function reportedLines(rule: unknown, file: string, folder = FIXTURES): string[] {
  const filename = path.join(folder, file);
  const text = readFileSync(filename, 'utf8');
  const lines = text.split('\n');
  return new Linter({ cwd: folder })
    .verify(
      text,
      {
        files: ['**/*.{js,ts}'],
        languageOptions: { parser },
        plugins: { own: { rules: { checked: ruleModule(rule) } } },
        rules: { 'own/checked': 'error' },
      },
      filename,
    )
    .map(({ line }) => String(lines[line - 1]).trim());
}

function linesBetween(file: string, first: string, last?: string): string[] {
  const text = readFileSync(path.join(FIXTURES, file), 'utf8');
  const lines = text
    .slice(text.indexOf(first), last === undefined ? undefined : text.indexOf(last))
    .split('\n');
  return lines
    .map((line) => line.trim())
    .filter((line) => line.startsWith('expect(') || line.startsWith('export const '));
}

it('knows lists from types, constants and functions of other files, and reports the rest', () => {
  const file = 'lists/membership.test.ts';

  expect(reportedLines(partialOutput, file)).toEqual([
    ...linesBetween(file, 'export function reported', 'export function shadowed'),
    "expect(ids).toContain('a');",
    "expect(NAMES).toContain('a');",
  ]);
});

it('follows export *, default exports, namespace members and properties of object constants', () => {
  const file = 'lists/imported.test.ts';

  expect(reportedLines(partialOutput, file)).toEqual(
    linesBetween(file, 'export function reported'),
  );
});

it('follows members, items and results to the types and values that hold a list', () => {
  const file = 'lists/held.test.ts';

  expect(reportedLines(partialOutput, file)).toEqual(
    linesBetween(file, 'export async function reported'),
  );
});

it('knows no type for a variable that a JavaScript file sets again', () => {
  expect(reportedLines(partialOutput, 'lists/untyped.test.js')).toEqual([
    "expect(out).toContain('a');",
  ]);
});

it('gives up on a name behind more than a hundred files of export *', () => {
  const root = temporary();
  const passing = Array.from({ length: 101 }, (_, index): [string, string] => [
    `f${String(index)}.ts`,
    `export * from './f${String(index + 1)}';`,
  ]);
  writeFiles(root, {
    ...Object.fromEntries(passing),
    'f101.ts': "export const NAMES = ['a'];",
    'far.test.ts': "import { NAMES } from './f0';\nexpect(NAMES).toContain('a');",
    'near.test.ts': "import { NAMES } from './f1';\nexpect(NAMES).toContain('a');",
  });

  expect(reportedLines(partialOutput, 'near.test.ts', root)).toEqual([]);
  expect(reportedLines(partialOutput, 'far.test.ts', root)).toEqual([
    "expect(NAMES).toContain('a');",
  ]);
});

it('reports a whole file that is imported with require', () => {
  const root = temporary();
  writeFiles(root, {
    'names.ts': "const NAMES = ['a'];\nexport = NAMES;",
    'names.test.ts': "import NAMES = require('./names');\nexpect(NAMES).toContain('a');",
  });

  expect(reportedLines(partialOutput, 'names.test.ts', root)).toEqual([
    "expect(NAMES).toContain('a');",
  ]);
});

it('still reports the result of a function that another file only declares', () => {
  const root = temporary();
  writeFiles(root, {
    'names.ts': 'export declare const names: () => string;',
    'names.test.ts': "import { names } from './names';\nexpect(names()).toContain('a');",
  });

  expect(reportedLines(partialOutput, 'names.test.ts', root)).toEqual([
    "expect(names()).toContain('a');",
  ]);
});

it('still reports a list from a file that does not parse or does not exist', () => {
  expect(reportedLines(partialOutput, 'lists/broken.test.ts')).toEqual([
    "expect(BROKEN).toContain('a');",
    "expect(GONE).toContain('a');",
  ]);
});

it('follows a converted tree through export *, default exports and namespace members', () => {
  const file = 'trees/passed.ts';

  expect(reportedLines(errorCheck, file)).toEqual(linesBetween(file, 'export const node ='));
});

it('leaves out walks over a converted tree and reports every walk that may read parser nodes', () => {
  expect(reportedLines(errorCheck, 'trees/walks.ts')).toEqual([
    'export const node = (value: Node) => value.children[0];',
    'export const renamed = (value: ParserNode) => value.children[0];',
    'export const extended = (value: Extended) => value.children[0];',
    'export const view = (value: View) => value.children[0];',
    'export const parsed = (value: Parsed) => value.children[0];',
    'export const mixed = (value: Mixed) => value.children[0];',
    'export const grammar = (value: Tree) => value.children[0];',
    'export const untyped = (value) => value.children[0];',
    'export const either = (value: Shape | Node) => value.children[0];',
    'export const held = (holder: Holder) => holder.node.children[0];',
    'export const absent = (holder: Holder) => holder.other.children[0];',
    'export const generic = <Shape>(value: Shape) => value.children[0];',
    'return current.children[0];',
    'return current.children[0];',
    'export const structural = (value: { children: readonly Shape[]; text: string }) => value.children[0];',
    'export const named = (holder: Holder, name: string) => holder[name].children[0];',
    "export const spelled = (holder: Holder) => holder['shape'].children[0];",
    'export const whole = (shapes: Shape[]) => shapes.children[0];',
    'export const keys = (value: keyof Shape) => value.children[0];',
    'export const qualified = (value: Parser.Shape) => value.children[0];',
    'export const indexed = (value: { [name: string]: unknown }) => value.children[0];',
    'export const inferred = () => unannotated().children[0];',
    'return current.children[0];',
    'return current.children[0];',
    'return shape.children[0];',
  ]);
});
