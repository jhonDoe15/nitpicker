import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../../shared/test-support/scratch-trees.mts';
import { projectCompilerOptions, withReExportedModules } from './module-resolution.mts';

const tree = scratchTrees('module-resolution-');

describe('the project modules behind a test', () => {
  it('resolves with defaults where the config holds no object', () => {
    const [options] = projectCompilerOptions(tree({ 'tsconfig.json': 'null' }));

    expect(options?.allowJs).toBe(true);
  });

  it('follows no re-exports out of the project', () => {
    const root = path.join(tree({ 'a.ts': "export * from './b';\n" }), 'sub');
    const project = { root, compilerOptions: [] };

    expect(withReExportedModules(project, ['../a.ts'], () => true)).toEqual(['../a.ts']);
  });
});
