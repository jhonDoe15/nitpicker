import { FS, runCases } from '../unowned-async/test-support/rule-cases.mts';

const LATE = 'setTimeout(() => expect(a).toBe(1))';

runCases('no-unowned-async-assertion callee and host forms', {
  valid: [
    "it('x', () => { new foo.Watcher(() => expect(a).toBe(1)); });",
    "it('x', () => { new (make())(() => expect(a).toBe(1)); });",
    "it('x', () => { emitter.items = () => expect(a).toBe(1); });",
    `it('x', () => { run().run(() => { ${LATE}; }); vi.runAllTimers(); });`,
    `it('x', (t) => { ${LATE}; t.clock.tick(1); });`,
    `it('x', () => { ${LATE}; const { advanceTimersByTime: go } = vi; go(1); });`,
    "let shared; it('x', () => { shared = new Promise((done) => { setTimeout(() => { expect(a).toBe(1); done(); }); }); return shared; });",
  ],
  invalid: [
    ["it('x', () => { (0, setTimeout)(() => expect(a).toBe(1)); });", 'timer', 'setTimeout'],
    ["it('x', () => { (setTimeout as Run)(() => expect(a).toBe(1)); });", 'timer', 'setTimeout'],
    ["it('x', () => { setTimeout!(() => expect(a).toBe(1)); });", 'timer', 'setTimeout'],
    [`it('x', () => { foo().run(() => { ${LATE}; }); });`, 'timer', 'setTimeout'],
    [
      "it('x', () => { new MutationObserver(() => expect(a).toBe(1)); });",
      'listener',
      'MutationObserver',
    ],
    [
      "it('x', () => { setImmediate(() => expect(a).toBe(1)); vi.advanceTimersByTime; });",
      'timer',
      'setImmediate',
    ],
    [`it('x', () => { ${LATE}; (() => 1)(); });`, 'timer', 'setTimeout'],
    [`it('x', () => { ${LATE}; new (make())(); });`, 'timer', 'setTimeout'],
    [`it('x', () => { ${LATE}; counter.ticks++; });`, 'timer', 'setTimeout'],
    [`it('x', async () => { ${LATE}; await new Other(go); });`, 'timer', 'setTimeout'],
    [`it('x', async () => { ${LATE}; await new Promise(resolve); });`, 'timer', 'setTimeout'],
    [`it('x', () => { button.onclick = () => expect(a).toBe(1); });`, 'listener', 'onclick'],
    [`${FS}it('x', () => { fs.readFile(p, () => { ${LATE}; }); });`, 'callback', 'readFile'],
  ],
});

runCases('no-unowned-async-assertion table tests with rows of different sizes', {
  valid: [`test.each([[1], [1, 2]])('x', (a, done) => { ${LATE}; done(); });`],
  invalid: [],
});
