import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { propertyName, rootName } from '../unowned-async/nodes.mts';
import { parsedExpression, parsedNodes } from '../../test-support/parsing/parsed.mts';

describe('propertyName', () => {
  it.each([
    ['a.b', 'b'],
    ["a['b']", 'b'],
    ['a[b]', undefined],
    ['a[1]', undefined],
    ['b', undefined],
  ])('reads the member of %s', (code, name) => {
    expect(propertyName(parsedExpression(code))).toBe(name);
  });

  it('reads no member name from a private field', () => {
    const members = parsedNodes('class A { #x; m() { this.#x; } }').filter(
      (node) => node.type === AST_NODE_TYPES.MemberExpression,
    );

    expect(members.map((member) => propertyName(member))).toEqual([undefined]);
  });

  it('reads no member of a missing node', () => {
    expect(propertyName(undefined)).toBeUndefined();
  });
});

describe('rootName', () => {
  it.each([
    ['a.b().c', 'a'],
    ['this.b()', 'this'],
    ["'a'.b()", undefined],
  ])('finds where %s starts', (code, name) => {
    expect(rootName(parsedExpression(code))).toBe(name);
  });
});
