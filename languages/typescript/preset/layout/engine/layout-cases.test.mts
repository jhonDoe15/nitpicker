import { describe, expect, it } from 'vitest';
import { layoutAnswers, layoutLists } from '../test-support/layout-answers.mts';
import type { LayoutPolicy } from '../../typed/layout-types.mts';
import cases from '../test-support/layout-cases.json' with { type: 'json' };

type Cases = {
  readonly files: readonly string[];
  readonly layouts: readonly {
    readonly name: string;
    readonly policy: LayoutPolicy;
    readonly lists: Readonly<Record<string, unknown>>;
    readonly answers: readonly string[];
  }[];
};

const CASES: Cases = cases;

describe('the layouts that the engine resolves too', () => {
  it.each(CASES.layouts)('resolves $name', ({ policy, lists, answers }) => {
    expect(layoutLists(policy)).toEqual(lists);
    expect(layoutAnswers(policy, CASES.files)).toEqual(answers);
  });
});
