import { existsSync, mkdirSync, mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { createStage } from './oxlint-stage.mts';
import { stageTreeSeed, withTreeFile } from './tree-file.mts';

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

describe('the repository listing of a lint stage', () => {
  function seededWith(loadsPlugins: readonly boolean[]) {
    const seed = vi.fn((_directory: string, file: string) => ({ LISTED: file }));
    const configs = loadsPlugins.map((loads) => ({ loadsPlugins: loads }));
    const environment = stageTreeSeed({ stage: project, configs, treeFile: 'tree.json' }, seed);
    return { environment, calls: seed.mock.calls };
  }

  it('is written when any pass loads a JavaScript plugin that reads it', () => {
    expect(seededWith([false, true])).toEqual({
      environment: { LISTED: 'tree.json' },
      calls: [[project, 'tree.json']],
    });
  });

  it('is not made when no pass loads one', () => {
    expect(seededWith([false, false])).toEqual({ environment: {}, calls: [] });
  });
});
