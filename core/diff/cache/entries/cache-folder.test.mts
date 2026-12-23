import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { resolveCacheStore } from '../cache-stores.mts';
import { cacheFolderProblem } from './cache-folder.mts';
import { createFindingsCache } from '../findings-cache.mts';
import { snapshotResume } from '../resume/snapshot-resume.mts';
import { checkpointed } from '../../execution/graph/checkpoints.mts';

const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-cache-folder-'));
const file = path.join(root, 'a-file');
writeFileSync(file, '');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function storeFor(folder: string) {
  return resolveCacheStore({ projectRoot: root, environment: { NITPICKER_CACHE_DIR: folder } });
}

describe('a findings cache folder that cannot be written', () => {
  it('is left unused and warned about when the path runs into a file', () => {
    const { store, warnings } = storeFor(path.join(file, 'cache'));

    expect(store).toBeUndefined();
    expect(warnings[0]).toContain(`${file} is not a folder`);
    expect(warnings).toEqual([expect.stringContaining('NITPICKER_CACHE_DIR')]);
  });

  it('is still read when it is only read-only', () => {
    const problem = cacheFolderProblem(root, () => {
      throw Object.assign(new Error('denied'), { code: 'EACCES' });
    });

    expect(problem?.blocked).toBe(false);
    expect(problem?.warning).toContain('(EACCES)');
  });

  it('is used without a warning when it can be made', () => {
    const { store, warnings } = storeFor(path.join(root, 'new', 'cache'));

    expect(store?.directory).toBe(path.join(root, 'new', 'cache'));
    expect(warnings).toEqual([]);
  });

  it('is warned about on a run of the whole project', () => {
    const lines: string[] = [];

    snapshotResume({
      options: { cache: true },
      currentProjectRoot: root,
      environment: { NITPICKER_CACHE_DIR: path.join(file, 'cache') },
      repositoryRoot: process.cwd(),
      relativeProjectPath: '',
      capturedSha: 'HEAD',
      headPolicy: {},
      scope: {},
      analyzers: [],
      stderr: { write: (line) => lines.push(line) },
    });

    expect(lines).toEqual([expect.stringContaining('NITPICKER_CACHE_DIR')]);
  });

  it('never ends an analyzer that saves its report', () => {
    const cache = createFindingsCache({
      store: undefined,
      directory: path.join(file, 'cache'),
      mergeBaseSha: 'base',
      projectRelativePath: '',
    });
    const checkpoint = cache.checkpointOf?.({ name: 'lint' });
    const outcome = { report: { findings: [] } };

    expect(checkpointed({ name: 'lint', checkpoint } as never, outcome as never, [])).toBe(outcome);
  });
});
