import { rule } from '../../test-assertions/no-unpinned-assertion.mts';
import { rule as noCopyPastedTests } from '../no-copy-pasted-tests.mts';
import { rule as noRealTimeRandomOrNetwork } from '../../test-isolation/no-real-time-random-or-network.mts';
import { rule as noSwitchedOff } from '../../test-assertions/no-switched-off-tests.mts';
import { rule as noUnownedAsync } from '../../test-assertions/unowned-async/no-unowned-async-assertion.mts';
import { typescriptRuleTester } from '../../test-support/rule-tester.mts';

const tester = typescriptRuleTester();
const LATE = "('x', () => { setTimeout(() => expect(a).toBe(1)); });";
const timer = [{ messageId: 'timer' }];

tester.run('no-unowned-async-assertion: where the binding comes from', noUnownedAsync, {
  valid: [
    `const it = require('other'); it${LATE}`,
    `const it = require(name); it${LATE}`,
    `const it = 1; it${LATE}`,
    `declare const it: Runner; it${LATE}`,
    `for (const it of runners) { it${LATE} }`,
  ],
  invalid: [
    { code: `const { it } = require('vitest'); it${LATE}`, errors: timer },
    { code: `const base = it; const test = base; test${LATE}`, errors: timer },
  ],
});

tester.run('no-unpinned-assertion is quiet without assertions', rule, {
  valid: ["it('a', () => {});"],
  invalid: [],
});

tester.run('no-copy-pasted-tests ignores statements that are not cases', noCopyPastedTests, {
  valid: ['run(1); run(2); run(3);', "it('a', a); it('b', b); it('c', c);", 'let a; let b; let c;'],
  invalid: [],
});

tester.run('no-real-time-random-or-network with unnamed callees', noRealTimeRandomOrNetwork, {
  valid: ['(() => 1)();', "client['fetch']();", 'make().get();'].map((code) => ({
    code,
    options: [{ network: true }],
  })),
  invalid: [],
});

tester.run('no-switched-off-tests on a call that declares no test', noSwitchedOff, {
  valid: ['run({ skip: true });'],
  invalid: [],
});
