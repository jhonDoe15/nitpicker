import { describe, expect, it } from 'vitest';
import { typeormCountEdits } from '../typeorm-count.mts';
import { callOf, probed } from '../../../support/test-support/probe.mts';

describe('typeormCountEdits', () => {
  it('has no edits for a call that is not made on a receiver', () => {
    expect(
      probed('find();', 'CallExpression', (node, context) =>
        typeormCountEdits(context, callOf(node)),
      ),
    ).toStrictEqual([undefined]);
  });
});
