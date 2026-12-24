import type { TSESLint } from '@typescript-eslint/utils';
import { Linter } from 'eslint';
import * as typescriptParser from '@typescript-eslint/parser';
import { describe, expect, it } from 'vitest';
import { children } from '../unowned-async/nodes.mts';
import { ruleModule } from '../../test-support/rule-tester.mts';

function childCounts(visitorKeys: Record<string, string[]> | undefined): number[] {
  const counts: number[] = [];
  const probe: TSESLint.RuleModule<'none'> = {
    meta: { type: 'problem', schema: [], messages: { none: 'none' } },
    create: (context) => ({
      Program: (program) => {
        counts.push(children(context, program).length, children(context, undefined).length);
      },
    }),
  };
  const parser = {
    parseForESLint: (code: string) => ({
      ...typescriptParser.parseForESLint(code),
      ...(visitorKeys === undefined ? {} : { visitorKeys }),
    }),
  };
  new Linter({ configType: 'flat' }).verify('one(); two();', [
    {
      plugins: { local: { rules: { probe: ruleModule(probe) } } },
      languageOptions: { parser },
      rules: { 'local/probe': 'error' },
    },
  ]);
  return counts;
}

describe('children', () => {
  it('lists the child nodes the parser names, and none for a missing node', () => {
    expect(childCounts(undefined)).toEqual([2, 0]);
  });

  it('lists none for a node type the parser gives no keys', () => {
    expect(childCounts({ Identifier: [] })).toEqual([0, 0]);
  });
});
