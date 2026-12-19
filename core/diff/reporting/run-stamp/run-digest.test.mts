import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { writeFiles } from '../../git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../git/test-support/git-repository.mts';
import { withRunWorkingTree } from './run-digest.mts';
import { RUN_WORKING_TREE_VARIABLE, runStamp } from './run-stamp.mts';

const { createGitRepository, temporaryRoot } = useGitFixtures();
const OUTPUT = 'reports/quality/snapshot';

afterEach(() => {
  vi.unstubAllEnvs();
});

function monorepo(value = 1): string {
  return createGitRepository({
    'packages/a/src/a.ts': `export const a = ${String(value)};\n`,
    'packages/b/src/b.ts': 'export const b = 1;\n',
  }).root;
}

function packageStamp(root: string, name: string) {
  return runStamp({
    projectRoot: path.join(root, 'packages', name),
    outputRoot: path.join(root, OUTPUT, 'packages', name),
  }).workingTree;
}

describe('one working-tree digest for every package of a run', () => {
  it('gives each package the digest taken before the packages started', () => {
    const root = monorepo();
    const roots = ['a', 'b'].map((name) => path.join(root, 'packages', name));
    const before = packageStamp(root, 'a');

    const stamps = withRunWorkingTree({ root, outputRoot: path.join(root, OUTPUT) }, roots, () => {
      const first = packageStamp(root, 'a');
      writeFiles(root, { [`${OUTPUT}/packages/a/summary.json`]: '{}\n' });
      writeFiles(root, { 'packages/b/reports/quality/diff/summary.json': '{}\n' });
      return [first, packageStamp(root, 'b')];
    });

    expect(stamps).toEqual([before, before]);
    expect(process.env[RUN_WORKING_TREE_VARIABLE]).toBeUndefined();
  });

  it('computes its own digest in another repository and after the run', async () => {
    const root = monorepo();
    const other = monorepo(2);
    const run = { root, outputRoot: path.join(root, OUTPUT) };

    const [inside, shared] = await withRunWorkingTree(run, [], async () =>
      Promise.resolve([packageStamp(other, 'a'), packageStamp(root, 'a')]),
    );
    writeFiles(root, { 'packages/a/src/new.ts': 'export const c = 1;\n' });

    expect(inside).toBe(packageStamp(other, 'a'));
    expect(inside).not.toBe(shared);
    expect(packageStamp(root, 'a')).not.toBe(shared);
    expect(process.env[RUN_WORKING_TREE_VARIABLE]).toBeUndefined();
  });

  it('ignores a value that cannot be read', () => {
    const root = monorepo();
    vi.stubEnv(RUN_WORKING_TREE_VARIABLE, '{');

    expect(packageStamp(root, 'a')).toMatch(/^[0-9a-f]{64}$/u);
  });

  it('puts back the value the variable had before the run', () => {
    const root = monorepo();
    vi.stubEnv(RUN_WORKING_TREE_VARIABLE, 'earlier');

    const inside = withRunWorkingTree(
      { root, outputRoot: path.join(root, OUTPUT) },
      [],
      () => process.env[RUN_WORKING_TREE_VARIABLE],
    );

    expect(inside).not.toBe('earlier');
    expect(process.env[RUN_WORKING_TREE_VARIABLE]).toBe('earlier');
  });

  it('runs outside a repository without sharing a digest', () => {
    const root = temporaryRoot('nitpicker-run-digest-plain-');

    const inside = withRunWorkingTree(
      { root, outputRoot: path.join(root, OUTPUT) },
      [],
      () => process.env[RUN_WORKING_TREE_VARIABLE],
    );

    expect(inside).toBeUndefined();
  });
});
