import { AST_NODE_TYPES } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { pMapFix } from '../p-map-fix.mts';

function planFor(code: string) {
  return probed({ code, selector: 'CallExpression:exit' }, (context, node) =>
    node.type === AST_NODE_TYPES.CallExpression ? pMapFix(context.sourceCode, node) : undefined,
  ).at(-1);
}

describe('limiting a p-map call', () => {
  it.each([
    'pMap(ids);',
    'pMap(ids, run, {}, 4);',
    'pMap(...args, run);',
    'pMap(ids, run, options);',
    'pMap(ids, run, { concurrency: 4 });',
    'pMap(ids, run, { concurrency: limit });',
    'pMap(ids, run, { concurrency() {} });',
    'pMap(ids, run, { concurrency: /* all */ Infinity });',
  ])('leaves %s alone', (code) => {
    expect(planFor(code)).toBeUndefined();
  });
});
