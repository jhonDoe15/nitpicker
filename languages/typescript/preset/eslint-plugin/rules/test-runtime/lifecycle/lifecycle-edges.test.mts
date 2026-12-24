import { typescriptRuleTester, ruleModule } from '../../../test-support/rule-tester.mts';
import { withoutFixes } from '../../../../eslint-config/rule-hints.mts';
import { rule as boundedTeardown } from './bounded-container-teardown.mts';
import { rule as chargedSetup } from './no-first-test-charged-setup.mts';
import { rule as fixedSleep } from './no-fixed-sleep-synchronization.mts';
import { rule as uninjectableDelay } from './no-uninjectable-delay.mts';

const tester = typescriptRuleTester();
const filename = '/repo/tests/integration/repository.test.ts';
const source = '/repo/src/service.ts';
const lines = (...parts: string[]) => parts.join('\n');
const inTest = (...parts: string[]) => ({ filename, code: lines(...parts) });

tester.run('bounded-container-teardown edges', withoutFixes(ruleModule(boundedTeardown)), {
  valid: [
    inTest("import { cache } from './cache';", 'afterAll(async () => { await cache.stop(); });'),
    inTest('function cache() {}', 'afterAll(async () => { await cache.stop(); });'),
    inTest("afterAll(() => { enum Stage { 'cache' = 1, Last = cache.stop() } });"),
  ],
  invalid: [
    {
      ...inTest('afterAll(async () => { await (container?.stop)(); });'),
      errors: [{ messageId: 'unboundedStop' }],
    },
  ],
});

function lazy(...load: string[]) {
  return inTest(
    'let cache;',
    `function load() { ${load.join(' ')} }`,
    "it('x', () => { load(); });",
  );
}

function charged(...load: string[]) {
  return { ...lazy(...load), errors: [{ messageId: 'chargedSetup' }] };
}

tester.run('no-first-test-charged-setup edges', chargedSetup, {
  valid: [
    lazy('warm(); cache = build(); return cache;'),
    lazy('if (other) warm(); cache = build();'),
    lazy('if (other) { warm(); } cache = build();'),
    lazy('if (ready) reset(); else cache = build();'),
    lazy('cache ?? build();'),
    lazy('registry.last = build();'),
    lazy('cache += count();'),
    inTest("it('x', () => { new Server(); });"),
  ],
  invalid: [
    charged('if (cache === null) cache = build(); return cache;'),
    charged('if (null === cache) cache = build(); return cache;'),
    charged('if (cache !== undefined) return cache; cache = build(); return cache;'),
    charged('if (cache) { return cache; } cache = build(); return cache;'),
  ],
});

tester.run('no-fixed-sleep-synchronization edges', fixedSleep, {
  valid: [
    inTest('await new Promise((resolve) => setTimeout());'),
    inTest('await expect(pending).rejects.toThrow();'),
    inTest('await expect((await waiter())()).rejects.toThrow();'),
  ],
  invalid: [],
});

const DELAY = 'const DELAY = 1000;';
const inSource = (...parts: string[]) => ({ filename: source, code: lines(DELAY, ...parts) });
const uninjectable = (owner: string) => ({
  messageId: 'uninjectableDelay',
  data: { timer: 'setTimeout', name: 'DELAY', value: '1000', owner },
});

tester.run('no-uninjectable-delay edges', uninjectableDelay, {
  valid: [
    inSource('setTimeout(tick, DELAY);'),
    inSource('register(() => setTimeout(tick, DELAY));'),
    inSource('let poll = () => setTimeout(tick, DELAY); export { poll };'),
    inSource('export function run({ every = DELAY }) { setTimeout(tick, DELAY); }'),
  ],
  invalid: [
    {
      ...inSource('const poll = () => setTimeout(tick, DELAY); export default poll;'),
      errors: [uninjectable('poll')],
    },
    {
      ...inSource('export default () => setTimeout(tick, DELAY);'),
      errors: [uninjectable('default')],
    },
  ],
});
