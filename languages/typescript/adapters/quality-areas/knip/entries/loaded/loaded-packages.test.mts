import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it, onTestFinished } from 'vitest';
import { withEngineNoticesSync } from '../../../../../../../shared/engine/notices/notice-scope.mts';
import { resolveLayout } from '../../../../../preset/layout.mts';
import { writeFileTree } from '../../../../test-support/file-tree.mts';
import { loadedPackages } from './loaded-packages.mts';

const MANIFEST = '{ "dependencies": { "left-pad": "1", "right-pad": "1", "spare": "1" } }';

function packagesIn(files: Readonly<Record<string, string>>, environment = process.env) {
  const projectRoot = mkdtempSync(path.join(tmpdir(), 'loaded-packages-'));
  onTestFinished(() => {
    rmSync(projectRoot, { recursive: true, force: true });
  });
  writeFileTree(projectRoot, { 'package.json': MANIFEST, ...files });
  return withEngineNoticesSync(() => loadedPackages({ projectRoot, environment }, resolveLayout()));
}

describe('loadedPackages', () => {
  it('names the loader and its packages, also in a test, and not in an excluded file', () => {
    const { value } = packagesIn({
      'src/main.ts': "const PAD = 'left-pad';\nawait import(PAD);\n",
      'src/main.test.ts': "for (const pad of ['right-pad']) await import(pad);\n",
      'dist/main.js': "const PAD = 'spare';\nawait import(PAD);\n",
    });

    expect(value).toEqual([
      { by: 'src/main.test.ts', packages: ['right-pad'] },
      { by: 'src/main.ts', packages: ['left-pad'] },
    ]);
  });

  it('finds nothing in a project without code', () => {
    expect(packagesIn({ 'README.md': '' })).toEqual({ value: [], runNotes: [], failures: [] });
  });

  it('has no answer without the engine, and notes that the search did not run', () => {
    const { value, runNotes } = packagesIn(
      { 'src/main.ts': '' },
      { ...process.env, NITPICKER_ENGINE: 'off' },
    );

    expect(value).toBeUndefined();
    expect(runNotes).toEqual([
      {
        tool: 'dead-code',
        message:
          'The search for packages that code loads by name did not run: the engine is off (NITPICKER_ENGINE=off) or has no binary for this platform. nitpicker does not start knip in their place; install or fix the engine to check them.',
      },
    ]);
  });
});
