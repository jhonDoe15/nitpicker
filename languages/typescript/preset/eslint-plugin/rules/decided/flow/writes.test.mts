import { rule } from '../no-decided-condition.mts';
import { decidedTester } from '../test-support/decided-tester.mts';

const { tester, typed, error } = decidedTester();
const ALWAYS_FALSE = 'alwaysFalse';
const ALWAYS_TRUE = 'alwaysTrue';
const ASSERT = 'import assert from "node:assert"; ';
const STRICT = 'import assert from "node:assert"; export function f(n: number, m: number) { ';

tester.run('no-decided-condition writes that undo a guard', rule, {
  valid: [
    'export function f(n: number) { let x = n; if (x > 0) return 0; x++; return x > 0 ? 1 : 2; }',
    'declare function g(): void; export function f(n: number) { let x = n; if (x > 0) return 0; try { g(); } catch { x = 5; } return x > 0 ? 1 : 2; }',
    'export function f(o: { a?: number }) { if (o.a === undefined) return 0; delete o.a; return o.a === undefined ? 1 : 2; }',
    'export function f(o: { on: boolean; n: number }) { return o.on ? [o.n = 1, !!o.on] : []; }',
  ].map((code) => typed(code)),
  invalid: [],
});

tester.run('no-decided-condition calls that assert nothing', rule, {
  valid: [
    'export function f(n: number) { assert(n > 0); return n <= 0 ? 1 : 2; }',
    'export function f(x: { assert(c: boolean): void }, n: number) { [x][0].assert(n > 0); return n <= 0 ? 1 : 2; }',
    `${STRICT}assert.strictEqual(n, m); return n > 3 ? 1 : 2; }`,
    `${STRICT}assert.equal(n, 5); return n > 3 ? 1 : 2; }`,
  ].map((code) => typed(code)),
  invalid: [
    typed(`${ASSERT}export function f(n: number) { assert(n > 0); return n <= 0 ? 1 : 2; }`, [
      error(ALWAYS_FALSE, 'n <= 0', 'line 1 throws unless `n > 0`'),
    ]),
  ],
});

tester.run('no-decided-condition assigned constants', rule, {
  valid: ['export function f(y: number) { const x = -y; return x === -5 ? 1 : 2; }'].map((code) =>
    typed(code),
  ),
  invalid: [
    typed('export function f() { const x = -5; return x === -5 ? 1 : 2; }', [
      error(ALWAYS_TRUE, 'x === -5', '`x` is set to `-5` on line 1'),
    ]),
    typed('export function f() { const x = `a`; return x === "a" ? 1 : 2; }', [
      error(ALWAYS_TRUE, 'x === "a"', '`x` is set to ``a`` on line 1'),
    ]),
    typed(
      'export function f(o: { n: number }, on: boolean) { return on ? [o.n = 1, !!on] : []; }',
      [error('coercionTrue', '!!on', 'it is only reached when `on` is true')],
    ),
    typed('export function f(m: string) { const y = m; return y === m ? 1 : 2; }', [
      error(ALWAYS_TRUE, 'y === m', '`y` is set to `m` on line 1'),
    ]),
  ],
});

tester.run('no-decided-condition facts carried into a closure', rule, {
  valid: [
    'declare function g(): number; export function f(n: number) { if (n > 1) return; return () => { const n = g(); return n > 1 ? 1 : 2; }; }',
    'export function f(n: number) { if (n > 1) return; return () => { function n() {} return (n as unknown as number) > 1 ? 1 : 2; }; }',
    'export function f(n: number) { if (n > 1) return; return () => { class n {} return (n as unknown as number) > 1 ? 1 : 2; }; }',
    'declare function g(): void; export function f(n: number) { if (n > 1) return; return () => { try { g(); } catch (n) { return (n as number) > 1 ? 1 : 2; } return 0; }; }',
  ].map((code) => typed(code)),
  invalid: [
    typed('export function f(n: number) { if (n > 1) return; return () => (n > 1 ? 1 : 2); }', [
      error(ALWAYS_FALSE, 'n > 1', 'line 1 returns when `n > 1` is true'),
    ]),
  ],
});

tester.run('no-decided-condition statement shapes', rule, {
  valid: [
    'export function f(n: number) { if (n > 1) return 1; else return 2; }',
    'export function f(n: number) { if (n > 1) {} return n > 1 ? 1 : 2; }',
    'export function f(s: string | null) { if (s === null) return 0; return s === null ? 1 : 2; }',
    'declare function g(): void; export function f(n: number) { for (;;) { if (n > 1) { g(); } return n; } }',
  ].map((code) => typed(code)),
  invalid: [
    typed(
      'declare function g(): void; export function f(n: number) { if (n > 1) { g(); } else { return 0; } return n > 1 ? 1 : 2; }',
      [error(ALWAYS_TRUE, 'n > 1', 'line 1 returns when `n > 1` is false')],
    ),
    typed(
      'declare function g(): void; export function f(n: number) { for (let i = 0; i < n; i += 1) { if (i < n) g(); } }',
      [error(ALWAYS_TRUE, 'i < n', 'the loop on line 1 only runs while `i < n`')],
    ),
    typed(
      'declare function g(): void; export function f(n: number) { if (n > 1) return; do { g(); } while (n > 1); }',
      [error(ALWAYS_FALSE, 'n > 1', 'line 1 returns when `n > 1` is true')],
    ),
    typed(
      'export function f(n: number) { if (n > 1) return 0; { if (n > 1) return 1; } return 2; }',
      [error(ALWAYS_FALSE, 'n > 1', 'line 1 returns when `n > 1` is true')],
    ),
    typed(
      'export function f(n: number) { if (n > 1) return 0; outer: { if (n > 1) break outer; } return 2; }',
      [error(ALWAYS_FALSE, 'n > 1', 'line 1 returns when `n > 1` is true')],
    ),
    typed(
      'declare function g(): void; export function f(n: number) { if (n > 1) return; try { g(); } finally { if (n > 1) g(); } }',
      [error(ALWAYS_FALSE, 'n > 1', 'line 1 returns when `n > 1` is true')],
    ),
    typed(
      'export function f(n: number, m: number) { if (n === 1 && m === 1) return 0; if (n === 1) { return m === 1 ? 1 : 2; } return 3; }',
      [error(ALWAYS_FALSE, 'm === 1', 'the conditions before it decide it together')],
    ),
  ],
});

tester.run('no-decided-condition switch subjects', rule, {
  valid: [
    'declare function g(): number; export function f(n: number) { if (n !== 1) return 0; switch (g()) { case 2: return 1; } return 2; }',
    'export function f(n: number, m: number) { switch (n) { case m: return n === m ? 1 : 2; } return 0; }',
    'export function f(n: number) { switch (n) { case 1: default: return n === 1 ? 1 : 2; } }',
    'export class C { kind = "x"; f() { switch (this.kind) { case "a": return 1; case "b": return 2; } return 0; } }',
  ].map((code) => typed(code)),
  invalid: [
    typed(
      'export function f(o: { kind: string }) { switch (o.kind) { case "a": return o.kind === "b" ? 1 : 2; } return 0; }',
      [
        error(
          ALWAYS_FALSE,
          'o.kind === "b"',
          'it is in the `case "a"` arm of the `switch` on line 1',
        ),
      ],
    ),
    typed(
      'export function f(n: number) { switch (n) { case 1: { return n === 2 ? 1 : 2; } case 2: return 3; } return 0; }',
      [{ messageId: ALWAYS_FALSE }],
    ),
    typed(
      'export function f(n: number) { if (n !== 1) return 0; switch (n) { case 1: return 1; } return 2; }',
      [error('alwaysTrue', 'n === 1', 'line 1 returns when `n !== 1` is true')],
    ),
    typed(
      'export function f(n: number) { if (n !== 1 && n !== 2) return 0; if (n === 2) return 0; switch (n) { case 1: return 1; } return 2; }',
      [error('alwaysTrue', 'n === 1', 'the conditions before it decide it together')],
    ),
  ],
});
