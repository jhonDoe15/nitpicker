import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { describe, expect, it, onTestFinished } from 'vitest';
import { withEngineNoticesSync } from '../../../../../../../shared/engine/notices/notice-scope.mts';
import { resolveLayout } from '../../../../../preset/layout.mts';
import { writeFileTree } from '../../../../test-support/file-tree.mts';
import { loadedFolders } from './loaded-folders.mts';

const LOADS = 'await import(`./jobs/${process.argv[2]}.ts`);\n';

function foldersIn(files: Readonly<Record<string, string>>, environment = process.env) {
  const projectRoot = mkdtempSync(path.join(tmpdir(), 'loaded-folders-'));
  onTestFinished(() => {
    rmSync(projectRoot, { recursive: true, force: true });
  });
  writeFileTree(projectRoot, files);
  return withEngineNoticesSync(() => loadedFolders({ projectRoot, environment }, resolveLayout()));
}

describe('loadedFolders', () => {
  it('names the loader and its files as glob patterns, without tests and excluded files', () => {
    const { value } = foldersIn({
      'src/main.ts': LOADS,
      'src/jobs/[id].ts': '',
      'src/jobs/mail.test.ts': '',
      'dist/main.js': LOADS,
      'dist/jobs/mail.js': '',
    });

    expect(value).toEqual([{ by: 'src/main.ts', entries: [String.raw`src/jobs/\[id\].ts`] }]);
  });

  it('finds nothing in a project without code', () => {
    expect(foldersIn({ 'README.md': '' })).toEqual({ value: [], runNotes: [], failures: [] });
  });

  it('notes that the search did not run without the engine', () => {
    const { value, runNotes } = foldersIn(
      { 'src/main.ts': LOADS, 'src/jobs/clean.ts': '' },
      { ...process.env, NITPICKER_ENGINE: 'off' },
    );

    expect(value).toEqual([]);
    expect(runNotes).toEqual([
      {
        tool: 'dead-code',
        message:
          'The search for folders that code loads at run time did not run: the engine is off (NITPICKER_ENGINE=off) or has no binary for this platform. nitpicker does not start knip in their place; install or fix the engine to check them.',
      },
    ]);
  });
});
