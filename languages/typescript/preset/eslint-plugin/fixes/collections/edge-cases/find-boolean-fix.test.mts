import { afterAll } from 'vitest';
import { typedCases } from '../../../test-support/typed-cases.mts';
import { rule } from '../../../rules/collections/pipelines/no-wasted-collection-step.mts';

const { tester, cleanup, typed } = typedCases('nitpicker-find-boolean-edges-', { lib: ['ES2023'] });
afterAll(cleanup);

const PRE = 'export {}; declare const users: { id: number }[];';
const found = [{ messageId: 'findAsBoolean' }];
const program = (expression: string) => `${PRE} export const r = ${expression};`;

tester.run('no-wasted-collection-step: find as boolean fix on a wrapped callee', rule, {
  valid: [],
  invalid: [
    {
      ...typed(program('!(users.find as typeof users.find)((u) => u.id === 1)'), found),
      output: null,
    },
  ],
});
