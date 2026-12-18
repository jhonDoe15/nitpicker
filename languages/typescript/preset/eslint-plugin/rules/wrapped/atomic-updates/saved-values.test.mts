import { TSESLint, type TSESTree } from '@typescript-eslint/utils';
import tseslint from 'typescript-eslint';
import { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import { ruleModule } from '../../../test-support/rule-tester.mts';
import { savedValuesOf } from './saved-values.mts';

type Found = TSESTree.Node[] | undefined;

function savedValuesOfEveryIdentifier(code: string): readonly Found[] {
  const found: Found[] = [];
  const probe: TSESLint.RuleModule<'unused', []> = {
    meta: { type: 'problem', schema: [], messages: { unused: 'unused' } },
    defaultOptions: [],
    create(context) {
      return {
        Identifier(node) {
          found.push(savedValuesOf(context.sourceCode, node));
        },
      };
    },
  };
  new Linter().verify(code, [
    {
      languageOptions: { parser: tseslint.parser },
      plugins: { local: { rules: { probe: ruleModule(probe) } } },
      rules: { 'local/probe': 'error' },
    },
  ]);
  return found;
}

describe('saved values of an identifier', () => {
  it('has no saved values for a name that is not declared', () => {
    expect(savedValuesOfEveryIdentifier('missing;')).toEqual([undefined]);
  });

  it('lists the values a declared name was given', () => {
    const [declaration, reference] = savedValuesOfEveryIdentifier('const kept = 1; kept;');

    expect(declaration?.map((value) => value.type)).toEqual(['Literal']);
    expect(reference?.map((value) => value.type)).toEqual(['Literal']);
  });
});
