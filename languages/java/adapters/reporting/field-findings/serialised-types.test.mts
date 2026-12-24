import { describe, expect, it } from 'vitest';
import { serialisedTypes } from './serialised-types.mts';

describe('serialisedTypes', () => {
  it('names no type for a file whose source cannot be read', () => {
    expect(serialisedTypes({ files: () => ['Gone.java'], source: () => undefined })).toEqual([]);
  });
});
