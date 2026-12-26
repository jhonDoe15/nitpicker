import { describe, expect, it } from 'vitest';
import { probed } from '../../../eslint-plugin/test-support/probes/probe.mts';
import { isPureExpression } from './expression-terms.mts';

function isPure(expression: string): boolean | undefined {
  const code = `class A extends B { #trim() {} f() { return (${expression}); } }`;
  const [verdict] = probed(code, 'ReturnStatement > .argument', isPureExpression);
  return verdict;
}

describe('an expression that changes nothing', () => {
  it.each([
    '1',
    "'a'",
    'null',
    '10n',
    '`text`',
    'name',
    'this',
    '!a',
    'a > 1',
    'a && b',
    'a ? b : c',
    'a.b',
    "a['b']",
    'a[0]!',
    'a as string',
    'a satisfies string',
    '<string>a',
    'a<string>',
    "a.startsWith('b')",
    'Number.isNaN(a)',
  ])('is %s', (expression) => {
    expect(isPure(expression)).toBe(true);
  });
});

describe('an expression that may change something', () => {
  it.each([
    'delete a.b',
    'a = 1',
    'a++',
    '`${a}`',
    '/a/u',
    '/a/u.test(b)',
    'a?.b',
    'a?.trim()',
    'a.trim?.()',
    'a()',
    'a.save()',
    'this.#trim()',
    'super.trim()',
    '() => a',
    'new A()',
    '#trim in a',
    'Math.random()',
    'a.includes(...b)',
  ])('is %s', (expression) => {
    expect(isPure(expression)).toBe(false);
  });
});
