import { spawn } from 'node:child_process';
import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { createRustContext } from '../../rust-steps.mts';
import { inWorkspaceBuild } from '../../execution/target-directory.mts';
import { inSharedBuild } from './shared-build.mts';

const temporaryRoot = temporaryRootMaker('rust-shared-build-');
const NO_WAIT = { cores: 4, waitMs: 0 };

function project() {
  const root = temporaryRoot();
  const context = createRustContext({
    projectRoot: root,
    environment: { XDG_CACHE_HOME: path.join(root, 'cache') },
  });
  const workspace = { workspaceRoot: root, packages: [] };
  const shared = inWorkspaceBuild(context, workspace, 'tests').targetDirectory;
  return { context, workspace, shared };
}

function lockOf(folder: string): string {
  return `${folder}.rust-test-build.lock`;
}

function heldByAnotherCrate(folder: string): void {
  writeFileSync(lockOf(folder), `${String(process.ppid)}\n`);
}

describe('inSharedBuild', () => {
  it('holds the test build folder of the workspace, also when the operation fails', () => {
    const { context, workspace, shared } = project();

    expect(() =>
      inSharedBuild(context, workspace, ({ targetDirectory }) => {
        throw new Error(`${targetDirectory} ${String(existsSync(lockOf(shared)))}`);
      }),
    ).toThrow(new Error(`${shared} true`));
    expect(existsSync(lockOf(shared))).toBe(false);
  });

  it('builds in the own folder of the crate when the wait is over', () => {
    const { context, workspace, shared } = project();
    heldByAnotherCrate(shared);

    const used = inSharedBuild(context, workspace, (build) => build, NO_WAIT);

    expect(used).toBe(context);
  });

  it('waits for the folder until another crate gives it back', () => {
    const { context, workspace, shared } = project();
    heldByAnotherCrate(shared);
    spawn('sh', ['-c', 'sleep 0.4; rm "$0"', lockOf(shared)]);

    const used = inSharedBuild(context, workspace, ({ targetDirectory }) => targetDirectory, {
      cores: 4,
      waitMs: 60_000,
    });

    expect(used).toBe(shared);
  });

  it('has one folder for every four cores', () => {
    const { context, workspace, shared } = project();
    heldByAnotherCrate(shared);
    const folderWith = (cores: number) =>
      inSharedBuild(context, workspace, ({ targetDirectory }) => targetDirectory, {
        cores,
        waitMs: 0,
      });

    expect(folderWith(1)).toBe(context.targetDirectory);
    expect(folderWith(7)).toBe(context.targetDirectory);
    expect(folderWith(8)).toBe(`${shared}-2`);
  });
});
