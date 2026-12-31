import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { inspectRepository } from '../plan/inspect.mts';
import type { MonorepoPlan } from '../project-types.mts';
import { basePlanOf, planInputsChanged } from './base-plan.mts';

const git = useGitFixtures();

function repository(files: Record<string, string>): ReturnType<typeof git.createGitRepository> {
  return git.createGitRepository(files, { prefix: 'nitpicker-base-plan-' });
}

function shapeOf(plan: MonorepoPlan | undefined) {
  if (plan === undefined) {
    throw new Error('expected a plan');
  }
  return {
    source: plan.source,
    rootConfig: plan.rootConfig,
    projects: plan.projects.map(({ path, preset, overlay, sharedFiles, configError }) => ({
      path,
      preset,
      overlay,
      sharedFiles,
      configError,
    })),
    undeclared: plan.undeclared,
  };
}

const WORKSPACE = {
  'package.json': '{"private":true,"workspaces":["packages/*"]}',
  'src/root.ts': 'export {};\n',
  'shared/base.json': '{"thresholds":{"fileLines":250}}',
  'packages/a/package.json': '{"name":"a"}',
  'packages/a/nitpicker.config.json': '{"extends":"../../shared/base.json"}',
  'packages/a/src/a.ts': 'export {};\n',
  'packages/b/pyproject.toml': '[project]\nname = "b"\n',
  'packages/b/nitpicker.config.json': '{"preset":"python"}',
  'packages/k/build.gradle.kts': '',
  'packages/k/nitpicker.config.json': '{"preset":"kotlin"}',
  'packages/k/src/A.kt': '',
};

describe('the plan of the base', () => {
  it('is the plan a checkout of the base gives, read from its plan files alone', () => {
    const { root, baseSha } = repository(WORKSPACE);

    const fromTree = basePlanOf({ repositoryRoot: root, prefix: '.', mergeBaseSha: baseSha });

    expect(shapeOf(fromTree.plan)).toEqual(shapeOf(inspectRepository({ root }).plan));
  });

  it('reads the base of a monorepo that sits in a folder of the repository', () => {
    const files = Object.fromEntries(
      Object.entries(WORKSPACE).map(([file, text]) => [`apps/${file}`, text]),
    );
    const { root, baseSha } = repository(files);

    const { plan } = basePlanOf({ repositoryRoot: root, prefix: 'apps', mergeBaseSha: baseSha });

    expect(shapeOf(plan)).toEqual(shapeOf(inspectRepository({ root: `${root}/apps` }).plan));
    expect(plan?.projects.map(({ path, preset }) => [path, preset])).toEqual([
      ['.', 'typescript'],
      ['packages/a', 'typescript'],
    ]);
  });

  it('finds a listed project folder that holds no file the plan reads', () => {
    const { root, baseSha } = repository({
      'nitpicker.config.json': JSON.stringify({
        projects: ['web', { path: 'tools', preset: 'python' }],
      }),
      'web/package.json': '{"name":"web"}',
      'tools/main.py': 'print(1)\n',
    });

    const result = basePlanOf({ repositoryRoot: root, prefix: '.', mergeBaseSha: baseSha });

    expect(result.plan?.projects.map(({ path, preset }) => [path, preset])).toEqual([
      ['web', 'typescript'],
      ['tools', 'python'],
    ]);
  });

  it('resolves a projects glob over Go modules from the base tree', () => {
    const { root, baseSha } = repository({
      'nitpicker.config.json': JSON.stringify({ projects: ['services/*'] }),
      'services/billing/go.mod': 'module example.com/billing\n',
      'services/billing/main.go': 'package main\n',
    });

    const result = basePlanOf({ repositoryRoot: root, prefix: '.', mergeBaseSha: baseSha });

    expect(result.problem).toBe(undefined);
    expect(result.plan?.projects.map(({ path, preset }) => [path, preset])).toEqual([
      ['services/billing', 'go'],
    ]);
  });

  it('has no plan for a base whose projects cannot be read, and says why', () => {
    const { root, baseSha } = repository({ 'nitpicker.config.json': '{"projects":["gone"]}' });

    const result = basePlanOf({ repositoryRoot: root, prefix: '.', mergeBaseSha: baseSha });

    expect(result.plan).toBe(undefined);
    expect(result.problem).toBe(
      'nitpicker.config.json: "projects" lists gone, which is not a folder under the base',
    );
  });
});

describe('a change that can change the plan', () => {
  function changedAfter(files: Record<string, string>, changed: string[]): boolean {
    const { root, baseSha } = repository(WORKSPACE);
    writeFiles(root, files);
    return planInputsChanged({ repositoryRoot: root, mergeBaseSha: baseSha, changed });
  }

  it('is not an edit of a source file or a new file no plan reads', () => {
    expect(
      changedAfter({ 'packages/a/src/a.ts': 'export const a = 1;\n', 'notes.md': '' }, [
        'notes.md',
        'packages/a/src/a.ts',
      ]),
    ).toBe(false);
  });

  it('is a new project file or a new source file', () => {
    expect(changedAfter({ 'tools/package.json': '{}' }, ['tools/package.json'])).toBe(true);
    expect(changedAfter({ 'svc/go.mod': 'module example.com/svc\n' }, ['svc/go.mod'])).toBe(true);
    expect(changedAfter({ 'packages/k/src/B.java': '' }, ['packages/k/src/B.java'])).toBe(true);
  });
});

describe('the base of a folder the base does not have', () => {
  it('has no plan', () => {
    const { root, baseSha } = repository(WORKSPACE);

    expect(
      ['gone', '..'].map((prefix) =>
        basePlanOf({ repositoryRoot: root, prefix, mergeBaseSha: baseSha }),
      ),
    ).toEqual([{ plan: undefined }, { plan: undefined }]);
  });
});
