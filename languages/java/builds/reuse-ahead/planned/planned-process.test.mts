import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  createReuseProjects,
  JAVA_ROOT,
} from '../../../adapters/reuse/test-support/reuse-projects.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';
import { GRADLE_PLAN_FILE, PLANNED_FILE, REQUEST_FILE, RESULT_FILE } from '../reuse-files.mts';
import { reviewRequest } from '../reuse-request.mts';

const { project } = createReuseProjects();

const FILE = `${JAVA_ROOT}/shop/Rules.java`;
const ROOTS = {
  sourceRoots: [JAVA_ROOT],
  kotlinSourceRoots: [],
  testSourceRoots: [],
  resourceRoots: [],
};
const ARGUMENTS = [...process.argv];

function setup(count = 1) {
  const root = project(
    Object.fromEntries(
      Array.from({ length: count }, (_, index) => [
        FILE.replace('Rules', `Rules${String(index)}`),
        `package shop;\nclass Rules${String(index)} {}\n`,
      ]),
    ),
  );
  const folder = path.join(root, 'run');
  mkdirSync(folder);
  return { root, folder };
}

async function computeIn(folder: string): Promise<void> {
  process.argv = [...ARGUMENTS.slice(0, 2), '0', folder, 'compute'];
  vi.resetModules();
  await import('../reuse-ahead-process.mts');
}

afterEach(() => {
  process.argv = [...ARGUMENTS];
  vi.restoreAllMocks();
});

describe('the reuse process computing a request', () => {
  it('computes the request it finds in its folder', async () => {
    const { root, folder } = setup();
    const projects = [{ qualifier: '', sourceRoots: [JAVA_ROOT] }];
    const request = reviewRequest(root, { projects, kotlin: false, policy: {} }) ?? '';
    writeFileSync(path.join(folder, REQUEST_FILE), request);

    await computeIn(folder);

    expect(readFileSync(path.join(folder, REQUEST_FILE), 'utf8')).toBe(request);
    expect(existsSync(path.join(folder, RESULT_FILE))).toBe(true);
  });

  it('computes the request of the plan when its folder holds none, and keeps it', async () => {
    const { root, folder } = setup(50);
    const planned = {
      projectRoot: root,
      reportBase: path.join(root, 'report'),
      planFile: path.join(folder, GRADLE_PLAN_FILE),
      policy: {},
    };
    writeFileSync(path.join(folder, PLANNED_FILE), JSON.stringify(planned));
    writeFileSync(
      path.join(folder, GRADLE_PLAN_FILE),
      JSON.stringify([{ key: 'root', dir: '', manifest: ROOTS }]),
    );

    await computeIn(folder);

    const request = parseJson(readFileSync(path.join(folder, REQUEST_FILE), 'utf8'));
    expect(fieldOf(request, 'projectRoot')).toBe(root);
    expect(existsSync(path.join(folder, RESULT_FILE))).toBe(true);
  });

  it('exits when its folder holds no request and no plan gives one', async () => {
    const { folder } = setup();
    writeFileSync(path.join(folder, PLANNED_FILE), '{');
    vi.spyOn(process, 'exit').mockImplementation(() => {
      throw new Error('exited');
    });

    await expect(computeIn(folder)).rejects.toThrow('exited');
    expect(existsSync(path.join(folder, REQUEST_FILE))).toBe(false);
  });
});
