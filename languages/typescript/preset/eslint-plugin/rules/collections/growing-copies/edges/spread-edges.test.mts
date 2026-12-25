import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../../no-accumulating-spread.mts';

const tester = typescriptRuleTester();

tester.run('no-accumulating-spread: edge forms', rule, {
  valid: [
    {
      name: 'growth in the loop test',
      code: `function f(n: N) { let x = []; for (; (x = [...x, n.next()]).length < 5; ) use(x); return x; }`,
    },
    {
      name: 'a named reducer over a written out list',
      code: `function add(list, x) { return [...list, x]; } function f(xs: X[]) { return [1, 2].reduce(add, []); }`,
    },
    {
      name: 'a helper result that is also counted',
      code: `function add(list, x) { return [...list, x]; } function f(xs: X[]) { let e = []; for (const x of xs) { e = add(e, x); e++; } return e; }`,
    },
    {
      name: 'a helper fed a global',
      code: `function add(list, x) { return [...list, x]; } function f(xs: X[]) { for (const x of xs) { entries = add(entries, x); } }`,
    },
    {
      name: 'a reducer over a written out list',
      code: `function f(xs: X[]) { return [1, 2].reduce((acc, x) => Object.assign({}, acc, { [x]: 1 }), {}); }`,
    },
    {
      name: 'growth for one key only',
      code: `function f(xs: X[]) { let o = {}; for (const [k, v] of xs) { if (k === 'a') o = { ...o, v }; } return o; }`,
    },
    {
      name: 'the same fixed key every pass',
      code: `function f(xs: X[]) { let o = {}; for (const k of xs) { o = { ...o, a: k }; } return o; }`,
    },
  ],
  invalid: [
    {
      name: 'growth in the loop update',
      code: `function f(n: N) { let x = []; for (; n.more; x = [...x, n.next()]) use(n); return x; }`,
      errors: [{ messageId: 'loopArray' }],
    },
    {
      name: 'growth of a field outside a class',
      code: `function f(xs: X[]) { for (const x of xs) { this.list = [...this.list, x]; } }`,
      errors: [{ messageId: 'loopProperty' }],
    },
    {
      name: 'a helper that adds a computed key',
      code: `function add(o, k) { return { ...o, [k]: 1 }; } function f(xs: X[]) { let e = {}; for (const x of xs) e = add(e, x); return e; }`,
      errors: [{ messageId: 'loopObject' }],
    },
    {
      name: 'growth in a for in loop',
      code: `function f(xs: X[]) { let x = []; for (const n in xs) { x = [...x, n]; } return x; }`,
      errors: [{ messageId: 'loopArray', suggestions: 1 }],
    },
  ],
});

tester.run('no-accumulating-spread: a helper that fills a field', rule, {
  valid: [
    `const add = (acc: O, k: string) => ({ ...acc, [k]: 1 }); for (const k of keys) { this.acc = add(this.acc, k); }`,
  ],
  invalid: [],
});
