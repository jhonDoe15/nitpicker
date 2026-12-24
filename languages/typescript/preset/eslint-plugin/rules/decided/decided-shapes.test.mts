import { typescriptRuleTester } from '../../test-support/rule-tester.mts';
import { rule } from './no-decided-condition.mts';
import { decidedTester } from './test-support/decided-tester.mts';

const { tester, typed, error } = decidedTester();
const ALWAYS_FALSE = 'alwaysFalse';

typescriptRuleTester().run('no-decided-condition without type information', rule, {
  valid: ['export function f(n: number) { if (n > 1) return 1; return n > 1 ? 2 : 3; }'],
  invalid: [],
});

const REPEATED = 'export function f(n: number) { if (big(n)) return 1; return big(n) ? 2 : 3; }';

tester.run('no-decided-condition same-file helpers', rule, {
  valid: [
    `const big = makeCheck(); declare function makeCheck(): (n: number) => boolean; ${REPEATED}`,
    `let big = (n: number) => n > 10; ${REPEATED}`,
    `async function big(n: number) { return n > 10; } ${REPEATED}`,
    `function big({ n }: { n: number }) { return n > 10; } export function f(a: { n: number }) { if (big(a)) return 1; return big(a) ? 2 : 3; }`,
    `declare function big(n: number): boolean; ${REPEATED}`,
    REPEATED,
  ].map((code) => typed(code)),
  invalid: [
    typed(`const big = function (n: number) { return n > 10; }; ${REPEATED}`, [
      { messageId: ALWAYS_FALSE },
    ]),
  ],
});

const BOX = 'declare const box: { get value(): number }; ';
const PLAIN = 'declare const box: { value: number }; ';
const READ_TWICE =
  'export function f() { if (box["value"] > 1) return 1; return box["value"] > 1 ? 2 : 3; }';

tester.run('no-decided-condition element access reads', rule, {
  valid: [typed(`${BOX}${READ_TWICE}`)],
  invalid: [
    typed(`${PLAIN}${READ_TWICE}`, [
      error(ALWAYS_FALSE, 'box["value"] > 1', 'line 1 returns when `box["value"] > 1` is true'),
    ]),
  ],
});

tester.run('no-decided-condition lengths and sizes', rule, {
  valid: [
    'export function f(x: any) { return x.size < 0 ? 1 : 2; }',
    'export function f(x: number) { return (x as any).length < 0 ? 1 : 2; }',
    'export function f(x: string | Set<number>) { return x.length < 0 ? 1 : 2; }',
    'export function f(x: { length: number }) { return x.length < 0 ? 1 : 2; }',
    'export function f(x: number) { return (x as never as { size: number }).size < 0 ? 1 : 2; }',
  ].map((code) => typed(code)),
  invalid: [
    typed('export function f(bytes: Uint8Array) { return bytes.length < 0 ? 1 : 2; }', [
      error(ALWAYS_FALSE, 'bytes.length < 0', 'a size or length is a whole number, never negative'),
    ]),
  ],
});
