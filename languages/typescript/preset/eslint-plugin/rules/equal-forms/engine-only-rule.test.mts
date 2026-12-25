import { TSESLint } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { rule as fullList } from './no-full-list-for-early-answer.mts';
import { rule as fullSplit } from './no-full-split-for-first-part.mts';
import { rule as keyList } from './no-key-list-lookup.mts';

describe('rules that only the engine answers', () => {
  it.each([
    ['no-full-list-for-early-answer', fullList],
    ['no-key-list-lookup', keyList],
    ['no-full-split-for-first-part', fullSplit],
  ])('%s says that it needs types and reports nothing by itself', (name, rule) => {
    const code =
      'export const a = (xs) => xs.map((x) => Object.keys(x).includes(x.id)).some(Boolean);';
    const config: TSESLint.FlatConfig.Config = {
      plugins: { own: { rules: { [name]: rule } } },
      rules: { [`own/${name}`]: 2 },
    };

    expect(rule.meta.docs).toHaveProperty('requiresTypeChecking', true);
    expect(new TSESLint.Linter().verify(code, config)).toStrictEqual([]);
  });
});
