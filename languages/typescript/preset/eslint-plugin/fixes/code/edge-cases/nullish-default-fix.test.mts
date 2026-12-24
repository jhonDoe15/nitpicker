import type { TSESTree } from '@typescript-eslint/utils';
import { describe, expect, it } from 'vitest';
import { probed } from '../../test-support/probe-calls.mts';
import { nullishDefaultFix } from '../nullish-default-fix.mts';

function plansFor(code: string): unknown[] {
  return probed({ code, selector: 'Identifier[name="limit"]' }, (context, node: TSESTree.Node) =>
    nullishDefaultFix(context.sourceCode, node),
  );
}

describe('nullish default fix', () => {
  it.each(['use(limit && 10);', 'const a = flag ? limit : 10;', 'use(limit);'])(
    'offers nothing where the identifier is not defaulted: %s',
    (code) => {
      expect(plansFor(code)).toStrictEqual([undefined]);
    },
  );
});
