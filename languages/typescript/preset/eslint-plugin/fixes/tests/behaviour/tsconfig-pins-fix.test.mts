import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { pinsFix } from '../tsconfig-pins-fix.mts';
import { fixedBy, propertyOf } from '../../support/test-support/probe.mts';

function pinned(code: string): string | undefined {
  return fixedBy(code, 'VariableDeclarator > ObjectExpression', (node, context) => {
    const property = propertyOf(node, 0);
    return property.type === AST_NODE_TYPES.Property
      ? pinsFix(context.sourceCode, property)
      : undefined;
  });
}

describe('pinsFix', () => {
  it('adds what compilerOptions lacks', () => {
    expect(pinned("const c = { compilerOptions: { types: ['node'] } };")).toStrictEqual(
      "const c = { compilerOptions: { types: ['node'], lib: ['ES2022'] } };",
    );
  });

  it('offers nothing when both are already pinned', () => {
    expect(pinned('const c = { compilerOptions: { types: [], noLib: true } };')).toBeUndefined();
  });
});
