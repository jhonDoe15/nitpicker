import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { SIBLING_IMPORTS_VARIABLE, siblingImportsEnvironment } from './sibling-imports-folder.mts';

describe('siblingImportsEnvironment', () => {
  it('points NITPICKER_SIBLING_IMPORTS at the sibling-imports subfolder of the run folder', () => {
    expect(siblingImportsEnvironment('/tmp/run')).toEqual({
      [SIBLING_IMPORTS_VARIABLE]: path.join('/tmp/run', 'sibling-imports'),
    });
  });
});
