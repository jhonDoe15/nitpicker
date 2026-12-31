import { describe, expect, it } from 'vitest';
import { membersUnder } from './built-on.mts';

describe('the workspace crates a crate builds on', () => {
  it('are the members under it anywhere in the tree of the whole selection', () => {
    const tree = [
      '0cli v0.1.0 (/work/cli)',
      '1base v0.1.0 (/work/base)',
      '2extra v0.1.0 (/work/extra)',
      '',
      '0app v0.1.0 (/work/app)',
      '1serde v1.0.0',
      '2derive v0.1.0 (proc-macro) (/work/derive)',
      '1base v0.1.0 (/work/base) (*)',
      '',
    ].join('\r\n');
    const members = new Set(['app', 'base', 'cli', 'derive', 'extra', 'other']);

    expect([...membersUnder(tree, 'app', members)].toSorted()).toEqual([
      'app',
      'base',
      'derive',
      'extra',
    ]);
  });
});
