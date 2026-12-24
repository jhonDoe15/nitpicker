import tseslint from 'typescript-eslint';
import type { TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { moduleReferencesOf, statementSources } from '../module-sources.mts';
import { specifiersOf } from '../production-imports.mts';
import path from 'node:path';

const tree = scratchTrees('nitpicker-module-sources-');

function referencesIn(source: string) {
  const root = tree({ 'sample.ts': source });
  return moduleReferencesOf(path.join(root, 'sample.ts'));
}

describe('the modules a file refers to', () => {
  it.each([
    ["import 'a';", true],
    ["import a from 'a';", true],
    ["import type a from 'a';", false],
    ["import * as a from 'a';", true],
    ["import {} from 'a';", true],
    ["import { type A } from 'a';", false],
    ["import a = require('a');", true],
    ["import type a = require('a');", false],
    ["void import('a');", true],
    ["require('a');", true],
  ])('reads %s', (source, runtime) => {
    expect(referencesIn(source)).toEqual([{ source: 'a', runtime, reexport: false }]);
  });

  it.each(['import a = A.b;', 'load("a");', 'require(name);'])(
    'reads nothing from %s',
    (source) => {
      expect(referencesIn(source)).toEqual([]);
    },
  );

  it('has no references for a file that does not exist', () => {
    expect(moduleReferencesOf('/nowhere/missing.ts')).toEqual([]);
  });

  it('has no specifiers for a path that is not a file', () => {
    expect(specifiersOf(tree({ 'sample.ts': '' }))).toEqual([]);
  });
});

function isProgram(value: unknown): value is TSESTree.Program {
  return 'body' in Object(value);
}

describe('the sources a top-level statement loads', () => {
  it.each([
    ["import 'a';", ['a']],
    ["export * from 'a';", ['a']],
    ["export { b } from 'a';", ['a']],
    ['export const b = 1;', []],
    ["import('a');", ['a']],
    ["import a = require('a');", ['a']],
    ['import a = A.b;', []],
    ["const a = require('a'), b = 1;", ['a']],
    ["load('a');", []],
    ['require(name);', []],
  ])('reads %s', (source, sources) => {
    const program = tseslint.parser.parseForESLint(source).ast;

    expect(isProgram(program) ? program.body.flatMap(statementSources) : program).toEqual(sources);
  });
});
