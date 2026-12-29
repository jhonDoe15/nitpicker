import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { resolveCacheStore } from '../cache-stores.mts';
import { cacheFolderProblem } from './cache-folder.mts';
import { createFindingsCache } from '../findings-cache.mts';
import { snapshotResume } from '../resume/snapshot-resume.mts';
import { checkpointed } from '../../execution/graph/checkpoints.mts';
import { task } from '../../execution/test-support/analyzer-task.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import { linkSentence } from '../../../../shared/messages/test-support/link-sentence.mts';

const CACHE = 'cache';
const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-cache-folder-'));
const file = path.join(root, 'a-file');
writeFileSync(file, '');

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function unwritable(folder: string, reason: string): string {
  return (
    `the findings cache folder ${folder} cannot be written (${reason}), so results are not saved in it; ` +
    `set NITPICKER_CACHE_DIR to a writable folder. ${textOf(linkSentence('cacheFolderUnwritable'))}`
  );
}

function storeFor(folder: string) {
  return resolveCacheStore({ projectRoot: root, environment: { NITPICKER_CACHE_DIR: folder } });
}

describe('a findings cache folder that cannot be written', () => {
  it('is left unused and warned about when the path runs into a file', () => {
    const { store, warnings } = storeFor(path.join(file, CACHE));

    expect(store).toBeUndefined();
    const folder = path.join(file, CACHE);
    expect(warnings).toEqual([unwritable(folder, `${file} is not a folder`)]);
  });

  it('is still read when it is only read-only', () => {
    const problem = cacheFolderProblem(root, () => {
      throw Object.assign(new Error('denied'), { code: 'EACCES' });
    });

    expect(problem?.blocked).toBe(false);
    expect(problem?.warning).toBe(unwritable(root, 'EACCES'));
  });

  it('is used without a warning when it can be made', () => {
    const { store, warnings } = storeFor(path.join(root, 'new', CACHE));

    expect(store?.directory).toBe(path.join(root, 'new', CACHE));
    expect(warnings).toEqual([]);
  });

  it('is warned about on a run of the whole project', () => {
    const lines: string[] = [];

    snapshotResume({
      options: { cache: true },
      currentProjectRoot: root,
      environment: { NITPICKER_CACHE_DIR: path.join(file, CACHE) },
      repositoryRoot: process.cwd(),
      relativeProjectPath: '',
      headSha: 'HEAD',
      capturedSha: 'HEAD',
      headPolicy: {},
      scope: {},
      analyzers: [],
      stderr: { write: (line) => lines.push(line) },
    });

    const warning = unwritable(path.join(file, CACHE), `${file} is not a folder`);
    expect(lines).toEqual([`nitpicker: ${warning}\n`]);
  });

  it('never ends an analyzer that saves its report', () => {
    const cache = createFindingsCache({
      store: undefined,
      directory: path.join(file, CACHE),
      mergeBaseSha: 'base',
      projectRelativePath: '',
    });
    const checkpoint = cache.checkpointOf?.({ name: 'lint' });
    const outcome = { name: 'lint', report: { findings: [] } };

    expect(checkpointed({ ...task('lint'), checkpoint }, outcome, [])).toBe(outcome);
  });
});
