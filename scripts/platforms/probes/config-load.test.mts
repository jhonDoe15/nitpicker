import { describe, expect, it } from 'vitest';
import { checkConfigLoad } from './config-load.mts';

describe('the config load probe', () => {
  it('loads a config written as a script in a child of the running runtime', () => {
    expect(checkConfigLoad).not.toThrow();
  });
});
