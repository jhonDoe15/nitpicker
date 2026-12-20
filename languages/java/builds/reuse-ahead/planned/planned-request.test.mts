import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  createReuseProjects,
  JAVA_ROOT,
} from '../../../adapters/reuse/test-support/reuse-projects.mts';
import { reportModuleProjects } from '../../project-wide.mts';
import { GRADLE_PLAN_FILE, PLANNED_FILE } from '../reuse-files.mts';
import { reviewRequest } from '../reuse-request.mts';
import { plannedReviewRequest } from './planned-request.mts';

const { project } = createReuseProjects();

const ROOTS = {
  sourceRoots: [JAVA_ROOT],
  kotlinSourceRoots: [],
  testSourceRoots: ['src/test/java'],
  resourceRoots: [],
};
const MODULE = { key: 'root', dir: '', manifest: ROOTS };

function sources(count: number): Record<string, string> {
  return Object.fromEntries(
    Array.from({ length: count }, (_, index) => [
      `${JAVA_ROOT}/shop/Rules${String(index)}.java`,
      `package shop;\nclass Rules${String(index)} {}\n`,
    ]),
  );
}

function setup(count = 50) {
  const root = project(sources(count));
  const folder = path.join(root, 'planned');
  mkdirSync(folder);
  const planned = { projectRoot: root, reportBase: path.join(root, 'report'), kotlin: false };
  writeFileSync(path.join(folder, PLANNED_FILE), JSON.stringify({ ...planned, policy: {} }));
  return { root, folder, reportBase: planned.reportBase };
}

function writePlan(folder: string, plan: unknown): void {
  writeFileSync(path.join(folder, GRADLE_PLAN_FILE), JSON.stringify(plan));
}

function expected(root: string, reportBase: string): string | undefined {
  const modules = [{ ...MODULE, path: ':', reportRoot: path.join(reportBase, 'root') }];
  const projects = reportModuleProjects(modules, 'root');
  return reviewRequest(root, { projects, kotlin: false, policy: {} });
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('plannedReviewRequest', () => {
  it('computes the request of the module plan Gradle wrote', () => {
    const { root, folder, reportBase } = setup();
    writePlan(folder, [MODULE]);

    expect(plannedReviewRequest(folder)).toBe(expected(root, reportBase));
  });

  it('waits for the plan, and reads it once Gradle writes it', () => {
    const { root, folder, reportBase } = setup();
    const waits: unknown[] = [];
    vi.spyOn(Atomics, 'wait').mockImplementation((...call) => {
      waits.push(call[3]);
      writePlan(folder, [MODULE]);
      return 'timed-out';
    });

    expect(plannedReviewRequest(folder)).toBe(expected(root, reportBase));
    expect(waits).toEqual([100]);
  });

  it('gives up when the supervisor that started it is gone', () => {
    const { folder } = setup();
    const parent = vi.spyOn(process, 'ppid', 'get');
    parent.mockReturnValueOnce(100).mockReturnValue(1);

    expect(plannedReviewRequest(folder)).toBeUndefined();
  });

  it('gives up when its folder is gone', () => {
    const { folder } = setup();
    vi.spyOn(Atomics, 'wait').mockImplementation(() => {
      rmSync(folder, { recursive: true });
      return 'timed-out';
    });

    expect(plannedReviewRequest(folder)).toBeUndefined();
  });

  it('computes nothing from a planned file that is not JSON', () => {
    const { folder } = setup();
    writeFileSync(path.join(folder, PLANNED_FILE), '{');

    expect(plannedReviewRequest(folder)).toBeUndefined();
  });

  it('computes nothing from a plan with no module', () => {
    const { folder } = setup();
    writePlan(folder, []);

    expect(plannedReviewRequest(folder)).toBeUndefined();
  });

  it('computes nothing from a plan with a module outside the report', () => {
    const { folder } = setup();
    writePlan(folder, [{ ...MODULE, key: '../elsewhere' }]);

    expect(plannedReviewRequest(folder)).toBeUndefined();
  });

  it('computes nothing for a project with too few sources', () => {
    const { folder } = setup(1);
    writePlan(folder, [MODULE]);

    expect(plannedReviewRequest(folder)).toBeUndefined();
  });
});
