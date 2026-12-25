import { typescriptRuleTester } from '../../../../test-support/rule-tester.mts';
import { rule } from '../../no-accumulator-concat.mts';

const tester = typescriptRuleTester();

tester.run('no-accumulator-concat: edge forms', rule, {
  valid: [
    {
      name: 'own method that starts over',
      code: `class A { private b = Buffer.alloc(0); reset() { this.b = Buffer.alloc(0); } f(s: S) { s.on('data', (c) => { this.b = Buffer.concat([this.b, c]); this.reset(); }); } }`,
    },
    {
      name: 'a length on the right side',
      code: `function f(s: S) { let b = Buffer.alloc(0); s.on('data', (c) => { b = Buffer.concat([b, c]); if (4 > b.length) return; use(b); }); }`,
    },
    {
      name: 'a local value named Buffer',
      code: `const Buffer = make(); function f(ps: P[]) { let d = e; for (const p of ps) d = Buffer.concat([d, p]); return d; }`,
    },
    {
      name: 'a computed method on a copy',
      code: `function f(xs: X[]) { let s = new Set(); for (const x of xs) { s = new Set(s)[m](x); } return s; }`,
    },
    {
      name: 'a local copy filled by a computed method',
      code: `function f(xs: X[]) { let s = new Set(); for (const x of xs) { const n = new Set(s); n[m](x); s = n; } return s; }`,
    },
    {
      name: 'a local copy with an add and a computed method',
      code: `function f(xs: X[]) { let s = new Set(); for (const x of xs) { const n = new Set(s); n.add(x); n[m](x); s = n; } return s; }`,
    },
    {
      name: 'a property of another object',
      code: `function f(xs: X[], other: O) { for (const x of xs) { other.items = other.items.concat(x); } }`,
    },
    {
      name: 'a field without a declaration',
      code: `class A { f(xs: X[]) { for (const x of xs) { this.items = this.items.concat(x); } } }`,
    },
    {
      name: 'a field without a start value',
      code: `class A { items; f(xs: X[]) { for (const x of xs) { this.items = this.items.concat(x); } } }`,
    },
    {
      name: 'a computed listener name in a loop',
      code: `function f(xs: X[], s: S) { for (const x of xs) { s[on]('data', (c) => { s.b = Buffer.concat([s.b, c]); }); } }`,
    },
    {
      name: 'a computed listener name',
      code: `function f(s: S) { let b = Buffer.alloc(0); s[on]('data', (c) => { b = Buffer.concat([b, c]); }); }`,
    },
    {
      name: 'growth in the loop test',
      code: `function f(n: N) { let x = []; for (; (x = [...x, n.next()]).length < 5; ) use(x); return x; }`,
    },
    {
      name: 'growth in the loop update',
      code: `function f(n: N) { let x = []; for (; n.more; x = [...x, n.next()]) use(n); return x; }`,
    },
    {
      name: 'growth of a field outside a class',
      code: `function f(xs: X[]) { for (const x of xs) { this.list = [...this.list, x]; } }`,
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
      name: 'a helper that adds nothing of the old value',
      code: `function add(o, k) { return { [k]: 1 }; } function f(xs: X[]) { let e = {}; for (const x of xs) e = add(e, x); return e; }`,
    },
    {
      name: 'a helper that adds a computed key',
      code: `function add(o, k) { return { ...o, [k]: 1 }; } function f(xs: X[]) { let e = {}; for (const x of xs) e = add(e, x); return e; }`,
    },
    {
      name: 'a reducer over a written out list',
      code: `function f(xs: X[]) { return [1, 2].reduce((acc, x) => Object.assign({}, acc, { [x]: 1 }), {}); }`,
    },
    {
      name: 'growth in a for in loop',
      code: `function f(xs: X[]) { let x = []; for (const n in xs) { x = [...x, n]; } return x; }`,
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
      name: 'another buffer is emptied',
      code: `function f(s: S) { let b = Buffer.alloc(0); s.on('data', (c) => { b = Buffer.concat([b, c]); other.length = 0; }); }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'a computed call in the listener',
      code: `function f(s: S) { let b = Buffer.alloc(0); s.on('data', (c) => { b = Buffer.concat([b, c]); x[m](); }); }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'own methods that do not start over',
      code: `class A { private b = Buffer.alloc(0); n = 1; other() {} f(s: S) { s.on('data', (c) => { this.b = Buffer.concat([this.b, c]); this.other(); this.gone(); }); } }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'compared with an unknown limit',
      code: `function f(s: S) { let b = Buffer.alloc(0); s.on('data', (c) => { b = Buffer.concat([b, c]); if (b.length < limit()) return; use(b); }); }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'another length is compared',
      code: `function f(s: S) { let b = Buffer.alloc(0); s.on('data', (c) => { b = Buffer.concat([b, c]); if (c.length < 8) return; use(b); }); }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'Buffer from node:buffer',
      code: `import { Buffer } from 'node:buffer'; function f(ps: P[]) { let d = e; for (const p of ps) d = Buffer.concat([d, p]); return d; }`,
      errors: [{ messageId: 'joinBytes' }],
    },
    {
      name: 'a concat onto the accumulator',
      code: `function f(xs: X[]) { return xs.reduce((acc, x) => { acc = acc.concat(x); return acc; }, []); }`,
      errors: [{ messageId: 'concat' }],
    },
  ],
});

tester.run('no-accumulator-concat: a join that keeps nothing', rule, {
  valid: [
    `let acc = Buffer.alloc(0); s.on('data', (chunk) => { acc = Buffer.concat([chunk, other]); });`,
    `let acc = Buffer.alloc(0); s.on('data', (chunk) => { acc = Buffer.concat([, chunk]); });`,
  ],
  invalid: [],
});
