import { describe, expect, it } from 'vitest';
import { removingProperty } from '../objects.mts';
import { fixedBy, propertyOf } from '../test-support/probe.mts';

function removed(code: string, index: number): string | undefined {
  return fixedBy(code, 'ObjectExpression', (node, context) =>
    removingProperty(context.sourceCode, propertyOf(node, index)),
  );
}

describe('removingProperty', () => {
  it.each([
    ['const o = { a: 1,   b: 2 };', 0, 'const o = { b: 2 };'],
    ['const o = { a: 1, b: 2 };', 1, 'const o = { a: 1 };'],
    ['const o = { a: 1 };', 0, 'const o = {};'],
    ['const o = { a: 1,\nb: 2 };', 0, 'const o = { \nb: 2 };'],
  ])('removes a property of %j', (code, index, output) => {
    expect(removed(code, index)).toStrictEqual(output);
  });

  it('keeps a property that a comment sits next to', () => {
    expect(removed('const o = { /* why */ a: 1 };', 0)).toBeUndefined();
  });
});
