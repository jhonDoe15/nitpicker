import { describe, expect, it } from 'vitest';
import { holdsNoSecrets } from './env-files.mts';

describe('holdsNoSecrets', () => {
  it('judges a name without any word by its value', () => {
    expect(holdsNoSecrets('_=hello\n')).toBe(true);
  });
});
