import { describe, expect, it } from 'vitest';
import { coercionSites } from './coercions.mts';
import { block, call, free, local, member, node, num, binary } from './test-support/flow-nodes.mts';
import { flowScope } from './test-support/flow-scope.mts';
import type { FlowNode } from './typed/decided-types.mts';

const x = local('x');
const bool = call(free('bool'), x);
const opaque = node('expression', { value: 'spread: x' });
const trueEquals = (subject: FlowNode) =>
  call(member(member(free('Boolean'), 'TRUE'), 'equals'), subject);

function reasons(root: FlowNode): string[][] {
  return coercionSites(root, flowScope()).map(({ facts }) => facts.map(({ reason }) => reason));
}

describe('the values a condition coerces to a boolean', () => {
  it('reads `Boolean.TRUE.equals` of a reference it can convert', () => {
    expect(reasons(trueEquals(x))).toEqual([[]]);
  });

  it('passes over `Boolean.TRUE.equals` of a reference it cannot convert', () => {
    expect(reasons(trueEquals(member(opaque, 'y')))).toEqual([]);
  });

  it.each([
    ['its else branch', node('if', {}, x, bool, block())],
    ['its then branch', node('if', {}, x, block(), bool)],
  ])('leaves an `if` with a block as %s to the statements', (_name, root) => {
    expect(reasons(root)).toEqual([]);
  });

  it('names a test without source text by its place', () => {
    const test = binary('>', x, num('0'));
    const silent: FlowNode = { kind: 'binary', value: '>', children: test.children };

    expect(reasons(node('conditional', {}, silent, bool, x))).toEqual([
      ['it is only reached when `the test before it` is true'],
    ]);
  });

  it('knows nothing from a test it cannot convert', () => {
    expect(reasons(node('conditional', {}, opaque, bool, x))).toEqual([[]]);
  });
});
