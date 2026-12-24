import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probes/probe.mts';
import { isKnownArray } from './static-shapes.mts';

const USED = 'CallExpression[callee.name="use"] > :first-child';

function isArrayOf(type: string): boolean | undefined {
  const [known] = probed(`function f(value: ${type}) { use(value); }`, USED, (node, probe) =>
    isKnownArray(probe, node),
  );
  return known;
}

describe('isKnownArray', () => {
  it.each([
    'string[]',
    'readonly string[]',
    '[string, number]',
    'Array<string>',
    'ReadonlyArray<string>',
    'Readonly<string[]>',
    'string[] | undefined',
    'string[] | null | [number]',
  ])('knows a parameter of type %s as an array', (type) => {
    expect(isArrayOf(type)).toBe(true);
  });

  it.each([
    'string',
    'Rows',
    'lib.Rows',
    'Readonly',
    'Set<string>',
    'string[] | string',
    'null | undefined',
  ])('does not take a parameter of type %s for an array', (type) => {
    expect(isArrayOf(type)).toBe(false);
  });
});
