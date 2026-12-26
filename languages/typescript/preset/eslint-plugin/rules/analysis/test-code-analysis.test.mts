import { expect, it } from 'vitest';
import { probed } from '../../test-support/probes/probe.mts';
import { memberName } from './test-code-analysis.mts';

it.each([
  ['vi.mock', 'mock'],
  ["vi['mock']", 'mock'],
  ['vi[`mock`]', 'mock'],
  ['vi[mock]', undefined],
  ['vi[0]', undefined],
  ['mock', undefined],
])('names the member %s reads', (expression, name) => {
  expect(probed(`f(${expression});`, 'CallExpression > .arguments', memberName)).toEqual([name]);
});

it('names no private member', () => {
  expect(probed('class A { #b; c = this.#b; }', 'MemberExpression', memberName)).toEqual([
    undefined,
  ]);
});
