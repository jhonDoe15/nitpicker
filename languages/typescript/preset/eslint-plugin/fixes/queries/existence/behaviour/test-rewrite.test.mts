import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { countPolarity, nullPolarity } from '../test-rewrite.mts';
import { probed } from '../../../support/test-support/probe.mts';

function polarities(code: string): (string | undefined)[][] {
  return probed(code, 'BinaryExpression', (node) =>
    node.type === AST_NODE_TYPES.BinaryExpression
      ? [nullPolarity(node, node.left), countPolarity(node, node.left)]
      : [],
  );
}

describe('nullPolarity and countPolarity', () => {
  it.each([
    ['row !== null;', 'present', undefined],
    ['row == undefined;', 'absent', undefined],
    ['row === undefined;', undefined, undefined],
    ['row < null;', undefined, undefined],
    ['row > other;', undefined, undefined],
    ['row > 0;', undefined, 'present'],
    ['row > 1;', undefined, undefined],
    ['row + 0;', undefined, undefined],
  ])('read %s', (code, byNull, byCount) => {
    expect(polarities(code)).toStrictEqual([[byNull, byCount]]);
  });
});
