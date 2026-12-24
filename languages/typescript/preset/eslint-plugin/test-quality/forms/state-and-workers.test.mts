import { rule as noSharedTestState } from '../no-shared-test-state.mts';
import { rule as noWorkerState } from '../concurrent-tests/no-worker-state-in-concurrent-tests.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const concurrent = (body: string) =>
  `import { it, vi } from 'vitest'; it.concurrent('a', async () => { ${body} }); it.concurrent('b', () => {});`;

tester.run('no-shared-test-state in bare blocks', noSharedTestState, {
  valid: ["describe('x', () => { const total = 0; it('a', () => { run(total); }); });"],
  invalid: [
    {
      code: "{ let total = 0; it('a', () => { total += 1; }); }",
      errors: [{ messageId: 'sharedState' }],
    },
  ],
});

tester.run('no-worker-state-in-concurrent-tests with a computed spy target', noWorkerState, {
  valid: [concurrent("vi.spyOn(make(), 'send');"), concurrent('vi.spyOn();')],
  invalid: [],
});
