import { existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { createStage } from './oxlint-stage.mts';
import { withTreeFile } from './tree-file.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-run-folders-test-')));
const project = path.join(root, 'project');
const run = path.join(root, 'run');
mkdirSync(project);
mkdirSync(run);

beforeEach(() => {
  vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, run);
});

afterEach(() => {
  vi.unstubAllEnvs();
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

describe('the temporary folders of a lint run', () => {
  it('are made in the folder the run removes, so a killed lint process leaves none', async () => {
    const stage = createStage(project, undefined);
    const tree = await withTreeFile((treeFile) => Promise.resolve(path.dirname(treeFile)));

    expect(path.dirname(stage.root)).toBe(run);
    expect(path.dirname(tree)).toBe(run);
    expect(existsSync(tree)).toBe(false);
  });
});
