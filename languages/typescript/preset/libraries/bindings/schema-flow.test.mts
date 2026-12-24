import { TSESLint, type TSESTree } from '@typescript-eslint/utils';
import tseslint from 'typescript-eslint';
import { describe, expect, it } from 'vitest';
import { isParsedBySchema, schemaContext } from '../schema-calls.mts';
import type { ValidationLibrary } from '../typed/library-types.mts';

const library: ValidationLibrary = {
  id: 'sample',
  packages: ['pkg'],
  phrase: 'a sample schema',
  call: 'schema.parse',
  example: 'schema.parse',
  anyReceiver: ['parse'],
  derivedReceiver: [],
  namespace: [],
  imported: [],
  transform: [],
  factories: ['make'],
  callable: false,
};

function parsed(
  code: string,
  selector = 'Identifier[name="input"]',
  libraries: readonly ValidationLibrary[] = [library],
): boolean[] {
  const results: boolean[] = [];
  const probe: TSESLint.RuleModule<'unused'> = {
    meta: { type: 'problem', schema: [], messages: { unused: 'unused' }, defaultOptions: [] },
    create: (context) => ({
      [selector]: (node: TSESTree.Node) => {
        results.push(isParsedBySchema(schemaContext(context), node, libraries));
      },
    }),
  };
  const messages = new TSESLint.Linter().verify(
    code,
    {
      files: ['**/*.ts'],
      languageOptions: { parser: tseslint.parser, sourceType: 'module' },
      plugins: { test: { rules: { probe } } },
      rules: { 'test/probe': 'error' },
    },
    { filename: 'sample.ts' },
  );
  expect(messages).toEqual([]);
  return results;
}

describe('whether a value reaches a schema parse', () => {
  it.each([
    ['schema.parse(input);', [true]],
    ['schema[`parse`](input);', [false]],
    ['schema[method](input);', [false]],
    ['class A { #parse() {} run() { this.#parse(input); } }', [false]],
    ['const check = make()(); check(input);', [false]],
    ["const check = require('pkg')[name](); check(input);", [false]],
    ['const value = input; use(value);', [false]],
  ])('follows %s', (code, results) => {
    expect(parsed(code)).toEqual(results);
  });

  it('stops at a value that is declared from itself', () => {
    expect(parsed('const a = a;', 'VariableDeclarator > Identifier.init')).toEqual([false]);
  });

  it('follows a callable schema through await', () => {
    const code = "import { load } from 'pkg'; const check = await load(); check(input);";
    const callable = [{ ...library, callable: true }];

    expect([parsed(code), parsed(code, undefined, callable)]).toEqual([[false], [true]]);
  });

  it('finds no parse above the whole program', () => {
    expect(parsed('input;', 'Program')).toEqual([false]);
  });
});
