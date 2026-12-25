import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, beforeAll, describe, expect, it, vi } from 'vitest';
import { createReuseProjects } from '../../adapters/reuse/test-support/reuse-projects.mts';
import { parseJson } from '../../../../shared/values/readers.mts';
import { REQUEST_FILE, RESULT_FILE } from './reuse-files.mts';
import { environmentWithoutGit } from '../../../../shared/test-support/environment/git-free-environment.mts';

const { project } = createReuseProjects();

const ARGUMENTS = [...process.argv];

afterEach(() => {
  process.argv = [...ARGUMENTS];
  vi.doUnmock('./reuse-ahead-compute.mts');
});

describe('the listing of a review process', () => {
  let root = '';

  beforeAll(() => {
    root = project({ 'src/First.java': 'class First {}\n' });
    execFileSync('git', ['init', '--quiet'], {
      cwd: root,
      env: { ...environmentWithoutGit(), GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' },
      timeout: 10_000,
    });
  });

  it('lists the checkout once for the whole run', async () => {
    const folder = path.join(root, '.git', 'run');
    mkdirSync(folder);
    writeFileSync(path.join(folder, REQUEST_FILE), JSON.stringify({ projectRoot: root }));
    process.argv = [...ARGUMENTS.slice(0, 2), '0', folder, 'compute'];
    vi.resetModules();
    vi.doMock('./reuse-ahead-compute.mts', async () => {
      const { projectFilePaths } =
        await import('../../../../shared/project-files/project-files.mts');
      return {
        plainWarningsOf: () => [],
        computeAheadPart: () => {
          const before = projectFilePaths(root);
          writeFileSync(path.join(root, 'src', 'Second.java'), 'class Second {}\n');
          return [before, projectFilePaths(root)];
        },
      };
    });

    await import('./reuse-ahead-process.mts');

    const result = path.join(folder, RESULT_FILE);
    expect(existsSync(result)).toBe(true);
    expect(parseJson(readFileSync(result, 'utf8'))).toEqual({
      stamps: {},
      part: [['src/First.java'], ['src/First.java']],
      notices: [],
      warnings: [],
    });
  });
});
