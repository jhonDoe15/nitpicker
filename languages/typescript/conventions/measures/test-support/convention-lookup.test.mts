import { describe, expect, it } from 'vitest';
import { detectedFor, measureOf } from './convention-lookup.mts';

describe('asking for a convention that does not exist', () => {
  it('fails for a detection and for a measure', () => {
    expect(() => measureOf([], 'none')).toThrow(new Error('No convention none'));
    expect(() => detectedFor({ definitions: [], source: undefined }, 'none')).toThrow(
      new Error('No detection for none'),
    );
  });
});
