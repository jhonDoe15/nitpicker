import { TSESLint, type TSESTree } from '@typescript-eslint/utils';
import tseslint from 'typescript-eslint';
import { describe, expect, it } from 'vitest';
import { destructuring, initializer, libraryBinding, variableOf } from '../module-bindings.mts';
import type { SourceCode } from '../typed/library-types.mts';

type Probe<Result> = (sourceCode: SourceCode, identifier: TSESTree.Identifier) => Result;

function probed<Result>(code: string, probe: Probe<Result>): Result[] {
  const results: Result[] = [];
  const rule: TSESLint.RuleModule<'unused'> = {
    meta: { type: 'problem', schema: [], messages: { unused: 'unused' }, defaultOptions: [] },
    create: (context) => ({
      'CallExpression[callee.name="probe"] > Identifier.arguments': (node: TSESTree.Identifier) => {
        results.push(probe(context.sourceCode, node));
      },
    }),
  };
  const messages = new TSESLint.Linter().verify(
    code,
    {
      files: ['**/*.ts'],
      languageOptions: { parser: tseslint.parser, sourceType: 'module' },
      plugins: { test: { rules: { probe: rule } } },
      rules: { 'test/probe': 'error' },
    },
    { filename: 'sample.ts' },
  );
  expect(messages).toEqual([]);
  return results;
}

const bindingIn = (code: string) =>
  probed(code, (sourceCode, node) => libraryBinding(variableOf(sourceCode, node), ['pkg', 'A']));

describe('the library binding of a name', () => {
  it.each([
    ["import x = require('pkg'); probe(x);", [{ source: 'pkg', name: undefined }]],
    ['import x = A.b; probe(x);', [undefined]],
    ["const { 'quoted': x } = require('pkg'); probe(x);", [{ source: 'pkg', name: 'quoted' }]],
    ["const { one: x = 1 } = require('pkg'); probe(x);", [{ source: 'pkg', name: 'one' }]],
    ["const { 1: x } = require('pkg'); probe(x);", [{ source: 'pkg', name: undefined }]],
    ["const { [`t`]: x } = require('pkg'); probe(x);", [{ source: 'pkg', name: undefined }]],
    ["const { ...x } = require('pkg'); probe(x);", [{ source: 'pkg', name: undefined }]],
    ["const x = require('pkg'); probe(x);", [{ source: 'pkg', name: undefined }]],
    ['let x; probe(x);', [undefined]],
    ['function f() {} probe(f);', [undefined]],
    ['probe(missing);', [undefined]],
  ])('reads %s', (code, bindings) => {
    expect(bindingIn(code)).toEqual(bindings);
  });
});

describe('the value a name is declared with', () => {
  it.each([
    ['let x; probe(x);', [undefined]],
    ['const x = 1; probe(x);', ['Literal']],
    ['var x = 1; var x = 2; probe(x);', [undefined]],
  ])('reads %s', (code, types) => {
    expect(
      probed(code, (sourceCode, node) => initializer(variableOf(sourceCode, node))?.type),
    ).toEqual(types);
  });

  it.each([
    ['const { run: x } = client; probe(x);', ['run']],
    ['const { ...x } = client; probe(x);', [undefined]],
    ["const { run: x } = require('pkg'); probe(x);", [undefined]],
    ['let x; probe(x);', [undefined]],
  ])('takes the destructured method from %s', (code, methods) => {
    expect(
      probed(code, (sourceCode, node) => destructuring(variableOf(sourceCode, node))?.method),
    ).toEqual(methods);
  });
});
