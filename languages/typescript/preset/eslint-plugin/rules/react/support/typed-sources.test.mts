import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { parsedFile } from './typed-sources.mts';

const own = fileURLToPath(import.meta.url);

describe('parsedFile', () => {
  it('parses a file that can be read', () => {
    expect(parsedFile(own)?.fileName).toBe(own);
  });

  it('gives nothing for a file that is missing', () => {
    expect(parsedFile(path.join(path.dirname(own), 'missing.ts'))).toBeUndefined();
  });
});
