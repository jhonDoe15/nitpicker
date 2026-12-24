import type { TSESTree } from '@typescript-eslint/utils';
import { parse } from '@typescript-eslint/parser';
import { describe, expect, it } from 'vitest';
import { fieldOf } from '../../../../../../shared/values/readers.mts';
import { isInertValue } from './inert-values.mts';

function isNode(value: unknown): value is TSESTree.Node {
  return typeof fieldOf(value, 'type') === 'string';
}

function inert(source: string): boolean {
  const expression = fieldOf(parse(`(${source});`).body[0], 'expression');
  if (!isNode(expression)) {
    throw new TypeError(`${source} is not an expression`);
  }
  return isInertValue(expression);
}

describe('isInertValue', () => {
  it.each([
    '1',
    'name',
    'this',
    '() => go()',
    '`plain`',
    '-1',
    '[1, [name]]',
    '{ a: 1, b: { c: [] } }',
    '{ get a() { return 1; } }',
    'value as number',
    'value satisfies number',
    'value!',
  ])('finds %s free of effects', (source) => {
    expect(inert(source)).toBe(true);
  });

  it.each([
    'go()',
    '`${go()}`',
    '-name',
    '!1',
    '[, 1]',
    '[...list]',
    '[1, go()]',
    '{ ...other }',
    '{ [key]: 1 }',
    'go() as number',
  ])('leaves %s to a person', (source) => {
    expect(inert(source)).toBe(false);
  });
});
