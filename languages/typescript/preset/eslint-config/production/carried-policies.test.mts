import { describe, expect, it } from 'vitest';
import { productionPolicy } from './carried-policies.mts';

describe('carried production policies', () => {
  it('rejects a name that no policy has', () => {
    expect(() => productionPolicy('eslint-style')).toThrow(
      'Unknown production policy eslint-style',
    );
  });
});
