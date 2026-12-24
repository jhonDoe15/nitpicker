import { describe, expect, it } from 'vitest';
import { projectMentions } from '../project/program.mts';
import { probed } from '../test-support/probe.mts';

describe('projectMentions', () => {
  it('assumes a mention when there is no type information to search', () => {
    expect(
      probed('const a = 1;', 'Program', (_node, context) => projectMentions(context, ['zzz'])),
    ).toStrictEqual([true]);
  });
});
