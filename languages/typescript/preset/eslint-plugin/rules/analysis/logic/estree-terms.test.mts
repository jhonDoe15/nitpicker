import { expect, it } from 'vitest';
import { probed } from '../../../test-support/probes/probe.mts';
import { toTerm } from './estree-terms.mts';

it('keeps a private field apart from the public one of the same name', () => {
  const [privateField] = probed(
    'class A { #size = 0; size = 0; f() { return this.#size; } }',
    'MemberExpression',
    (node, { sourceCode }) => toTerm(node, sourceCode),
  );

  expect([privateField?.kind, privateField?.value]).toEqual(['member', '#size']);
});
