import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { parse } from '@typescript-eslint/typescript-estree';
import { describe, expect, it } from 'vitest';
import { isInertValue } from './inert-values.mts';

function inert(source: string): boolean {
  const [statement] = parse(`(${source});`).body;
  if (statement?.type !== AST_NODE_TYPES.ExpressionStatement) {
    throw new TypeError(`${source} is not an expression`);
  }
  return isInertValue(statement.expression);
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
