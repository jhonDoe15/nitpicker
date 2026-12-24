import { describe, expect, it } from 'vitest';
import { concurrencyLimitFix } from '../../reactive/concurrency-limit-fix.mts';
import { callOf, fixedBy } from '../../support/test-support/probe.mts';

function limited(code: string): string | undefined {
  return fixedBy(code, 'Program > ExpressionStatement > CallExpression', (node, context) =>
    concurrencyLimitFix(context.sourceCode, callOf(node), {
      operator: 'mergeMap',
      isUnlimited: () => true,
      isSelector: () => false,
    }),
  );
}

describe('concurrencyLimitFix for mergeMap', () => {
  it.each([
    ['mergeMap(load);', 'mergeMap(load, 8);'],
    ['mergeMap(load, Infinity);', 'mergeMap(load, 8);'],
  ])('limits %s', (code, output) => {
    expect(limited(code)).toStrictEqual(output);
  });

  it.each([
    ['a comment inside the limit', 'mergeMap(load, (/* all */ Infinity) as number);'],
    ['no argument at all', 'mergeMap();'],
    ['three arguments', 'mergeMap(load, pick, Infinity);'],
  ])('leaves %s alone', (_name, code) => {
    expect(limited(code)).toBeUndefined();
  });
});
