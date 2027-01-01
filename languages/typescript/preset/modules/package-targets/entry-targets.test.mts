import { describe, expect, it } from 'vitest';
import { entryTargets, sourceCandidates } from './entry-targets.mts';

describe('entries of a workspace package', () => {
  it('reads the export of a subpath before the subpath itself', () => {
    expect(entryTargets({ exports: { './tool': './dist/tool.js' } }, 'tool')).toEqual([
      './dist/tool.js',
      'tool',
    ]);
    expect(entryTargets({ exports: './dist/index.js' }, 'tool')).toEqual(['tool']);
  });

  it('does not read other subpaths as the root entry', () => {
    expect(entryTargets({ exports: { './tool': './dist/tool.js' } }, '')).toEqual(['index.js']);
  });

  it('looks for the sources of a declaration, not the declaration', () => {
    expect(sourceCandidates('./dist/index.d.ts')).toEqual([
      'dist/index.ts',
      'dist/index.tsx',
      'src/index.ts',
      'src/index.tsx',
      'index.ts',
      'index.tsx',
    ]);
  });
});
