import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { createRustContext } from '../../rust-steps.mts';
import { inWorkspaceBuild } from '../../execution/target-directory.mts';
import { inSharedBuild } from './shared-build.mts';

const temporaryRoot = temporaryRootMaker('rust-shared-build-');

function project(timeoutMs = 0) {
  const root = temporaryRoot();
  const context = {
    ...createRustContext({
      projectRoot: root,
      environment: { XDG_CACHE_HOME: path.join(root, 'cache') },
    }),
    timeoutMs,
  };
  const workspace = { workspaceRoot: root, packages: [] };
  const shared = inWorkspaceBuild(context, workspace, 'tests').targetDirectory;
  return { crate: { context, workspace, cores: 4 }, own: context.targetDirectory, shared };
}

function lockOf(folder: string): string {
  return `${folder}.rust-test-build.lock`;
}

function heldByAnotherCrate(folder: string): void {
  writeFileSync(lockOf(folder), `${String(process.ppid)}\n`);
}

function folderOf(crate: Parameters<typeof inSharedBuild>[0]): string {
  return inSharedBuild(crate, ({ targetDirectory }) => targetDirectory);
}

describe('inSharedBuild', () => {
  it('holds the test build folder of the workspace, also when the operation fails', () => {
    const { crate, shared } = project();

    expect(() =>
      inSharedBuild(crate, ({ targetDirectory }) => {
        throw new Error(`${targetDirectory} ${String(existsSync(lockOf(shared)))}`);
      }),
    ).toThrow(new Error(`${shared} true`));
    expect(existsSync(lockOf(shared))).toBe(false);
  });

  it('waits a tenth of the time limit, then builds in the own folder of the crate', () => {
    const { crate, own, shared } = project(3000);
    heldByAnotherCrate(shared);

    const started = performance.now();

    expect(folderOf(crate)).toBe(own);
    expect(performance.now() - started).toBeGreaterThanOrEqual(290);
  });

  it('takes the folder when another crate gives it back in time', () => {
    const { crate, shared } = project(600_000);
    heldByAnotherCrate(shared);
    spawn('sh', ['-c', 'sleep 0.4; rm "$0"', lockOf(shared)]);

    expect(folderOf(crate)).toBe(shared);
  });

  it('builds in the own folder of the crate on a disk that has no locks', () => {
    const { crate, own, shared } = project();
    mkdirSync(path.join(lockOf(shared), 'no-lock-file'), { recursive: true });

    expect(folderOf(crate)).toBe(own);
  });

  it.each([
    [1, 'head'],
    [7, 'head'],
    [8, 'tests-2'],
  ])('finds a second folder only for every four of %i cores', (cores, folder) => {
    const { crate, shared } = project();
    heldByAnotherCrate(shared);

    expect(path.basename(folderOf({ ...crate, cores }))).toBe(folder);
  });
});
