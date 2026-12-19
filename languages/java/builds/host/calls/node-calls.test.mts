import { describe, expect, it } from 'vitest';
import { requestOf } from './node-calls.mts';

function line(fields: Record<string, unknown>): string {
  return JSON.stringify({
    id: 'call-1',
    url: 'file:///targets.mjs',
    name: 'main',
    arguments: [],
    ...fields,
  });
}

describe('requestOf', () => {
  it('removes the variables the request sets to null and the ones it lists as unset', () => {
    const request = requestOf(
      line({
        environment: { KEPT: 'value', DROPPED: null },
        unset: ['LISTED'],
        replaceEnvironment: false,
      }),
    );

    expect(request).toEqual({
      id: 'call-1',
      url: 'file:///targets.mjs',
      name: 'main',
      arguments: [],
      environment: { KEPT: 'value' },
      unset: ['LISTED', 'DROPPED'],
      replaceEnvironment: false,
    });
  });
});
