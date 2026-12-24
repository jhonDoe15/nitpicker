import { decidedTester } from '../../test-support/decided-tester.mts';
import { rule } from '../../no-decided-condition.mts';

const { tester, typed, error } = decidedTester();
const DECLARED =
  'declare function reset(): boolean; declare function show(...values: unknown[]): boolean; type Box = { n: number; m: number; on: boolean }; ';
const ALWAYS_TRUE = 'alwaysTrue';
const IN_BRANCH = 'it is in the true branch of the conditional `o.n === 1` on line 1';

function inConditional(value: string): string {
  return `${DECLARED}export function f(o: Box, y: boolean) { return o.n === 1 ? ${value} : false; }`;
}

tester.run('no-decided-condition after effects earlier in the same expression', rule, {
  valid: [
    inConditional('(reset(), o.n === 1 || reset())'),
    inConditional('(reset(), o.n === 1 || y)'),
    inConditional('reset() && o.n === 1'),
    inConditional('reset() || o.n === 1'),
    inConditional('!(reset() || o.n === 1) && y'),
    inConditional('y && (reset() || o.n === 1)'),
    inConditional('show(reset(), o.n === 1 || y)'),
    inConditional('show(o.n = 2, o.n === 1 ? 1 : 2)'),
    inConditional('(reset() ? (o.n === 1 ? 1 : 2) : 3)'),
    inConditional('[reset(), { at: o.n === 1 || y }]'),
  ].map((code) => typed(code)),
  invalid: [
    typed(inConditional('(o.n === 1 || y)'), [error(ALWAYS_TRUE, 'o.n === 1', IN_BRANCH)]),
    typed(inConditional('(o.n === 1 || reset())'), [
      error(ALWAYS_TRUE, 'o.n === 1 || reset()', IN_BRANCH),
    ]),
    typed(inConditional('o.n === 1 && show(() => reset())'), [
      error(ALWAYS_TRUE, 'o.n === 1', IN_BRANCH),
    ]),
    typed(inConditional('o.n === 1 && reset()'), [error(ALWAYS_TRUE, 'o.n === 1', IN_BRANCH)]),
    typed(inConditional('show(o.n === 1 || y, reset())'), [
      error(ALWAYS_TRUE, 'o.n === 1', IN_BRANCH),
    ]),
    typed(inConditional('show(() => reset(), o.n === 1 || y)'), [
      error(ALWAYS_TRUE, 'o.n === 1', IN_BRANCH),
    ]),
    typed(inConditional('(o.m === 2 ? reset() : o.n === 1 || y)'), [
      error(ALWAYS_TRUE, 'o.n === 1', IN_BRANCH),
    ]),
    typed(
      `${DECLARED}export function f(n: number) { return n === 1 ? show(reset(), n === 1 || reset()) : false; }`,
      [
        error(
          ALWAYS_TRUE,
          'n === 1 || reset()',
          'it is in the true branch of the conditional `n === 1` on line 1',
        ),
      ],
    ),
  ],
});
