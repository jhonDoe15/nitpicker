import { describe, expect, it } from 'vitest';
import { knownKeys, unboundKey } from './known-keys.mts';

const index = knownKeys({
  metadata: {
    groups: ['server'],
    properties: [
      { name: 'server.port', type: 'java.lang.Integer', removed: false },
      {
        name: 'spring.datasource.url',
        type: 'java.lang.String',
        removed: false,
      },
    ],
  },
  classes: { exact: [], open: [], owned: [] },
  references: { exact: [], open: [], presence: [] },
});

describe('unboundKey for a misspelled first segment', () => {
  it('suggests the corrected prefix, or the closest key under it', () => {
    expect([
      unboundKey(index, 'spring.datasouce')?.replacement,
      unboundKey(index, 'sever.prot')?.replacement,
    ]).toEqual(['spring.datasource', 'server.port']);
  });

  it('names no replacement when nothing under the corrected prefix is known', () => {
    const bare = knownKeys({
      metadata: {
        groups: [],
        properties: [
          {
            name: 'server.port',
            type: 'java.lang.Integer',
            removed: false,
          },
        ],
      },
      classes: { exact: [], open: [], owned: [] },
      references: { exact: [], open: [], presence: [] },
    });

    expect(unboundKey(bare, 'sever.prot')).toEqual({ prefix: 'server' });
  });
});
