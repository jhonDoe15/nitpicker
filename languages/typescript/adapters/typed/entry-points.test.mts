import { describe, expect, it } from 'vitest';
import { importEntryPointAnalyzer } from './entry-points.mts';
import { importPrettier } from './checks/prettier-layers.mts';

const MODULE = 'data:text/javascript,export default {}';

describe('the entry point analyzer', () => {
  it('is the function the module exports under that name', async () => {
    const url = 'data:text/javascript,export const analyzeEntryPoints = () => 1';

    await expect(importEntryPointAnalyzer(url)).resolves.toBeTypeOf('function');
  });
});

describe('a module that lacks what it is loaded for', () => {
  it('is not an entry point analyzer', async () => {
    await expect(importEntryPointAnalyzer(MODULE)).rejects.toThrow(
      new TypeError(`${MODULE} does not export analyzeEntryPoints`),
    );
  });

  it('is not the case for Prettier itself', async () => {
    await expect(importPrettier(import.meta.resolve('prettier'))).resolves.toHaveProperty(
      'getFileInfo',
      expect.any(Function),
    );
  });

  it('is not Prettier', async () => {
    await expect(importPrettier(MODULE)).rejects.toThrow(
      new TypeError(`${MODULE} is not the Prettier API`),
    );
  });
});
