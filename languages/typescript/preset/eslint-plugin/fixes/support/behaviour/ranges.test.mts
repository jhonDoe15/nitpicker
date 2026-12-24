import { describe, expect, it } from 'vitest';
import { removingStatement } from '../ranges.mts';
import { fixedBy } from '../test-support/probe.mts';

function removed(code: string): string | undefined {
  return fixedBy(code, 'ExpressionStatement', (node, context) =>
    removingStatement(context.sourceCode, node),
  );
}

describe('removingStatement', () => {
  it('removes the whole line of a statement', () => {
    expect(removed('a();\nlet b = 1;')).toStrictEqual('let b = 1;');
  });

  it('keeps a statement that holds a comment', () => {
    expect(removed('a(/* why */);')).toBeUndefined();
  });
});
