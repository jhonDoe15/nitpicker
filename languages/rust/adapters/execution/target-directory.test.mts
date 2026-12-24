import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../core/test-support/temporary-roots.mts';
import { createRustContext } from '../rust-steps.mts';
import { inWorkspaceBuild } from './target-directory.mts';
import { writeFiles } from '../../../../core/test-support/temporary-roots.mts';

const temporaryRoot = temporaryRootMaker('rust-target-');

function contexts(environment: (root: string) => Record<string, string>) {
  const root = temporaryRoot();
  writeFiles(root, { 'crates/a/Cargo.toml': '', 'crates/b/Cargo.toml': '' });
  const workspace = { workspaceRoot: root, packages: [] };
  const [a, b, top] = ['crates/a', 'crates/b', '.'].map((folder) =>
    createRustContext({ projectRoot: path.join(root, folder), environment: environment(root) }),
  );
  if (a === undefined || b === undefined || top === undefined) {
    throw new Error('expected three contexts');
  }
  return { a, b, top, workspace };
}

describe('the build folder of a project', () => {
  it.each([
    ['the cache', (root: string) => ({ XDG_CACHE_HOME: path.join(root, '.cache') })],
    ['CARGO_TARGET_DIR', (root: string) => ({ CARGO_TARGET_DIR: path.join(root, 'out') })],
    ['a relative CARGO_TARGET_DIR', () => ({ CARGO_TARGET_DIR: 'out' })],
  ])('is its own in %s, and the one of the workspace for the lint build', (_name, environment) => {
    const { a, b, top, workspace } = contexts(environment);

    expect(new Set([a, b, top].map(({ targetDirectory }) => targetDirectory)).size).toBe(3);
    expect(inWorkspaceBuild(a, workspace).targetDirectory).toBe(top.targetDirectory);
    expect(inWorkspaceBuild(b, workspace).targetDirectory).toBe(top.targetDirectory);
    expect(inWorkspaceBuild(top, workspace)).toBe(top);
  });

  it.each([
    ['the cache', (root: string) => ({ XDG_CACHE_HOME: path.join(root, '.cache') })],
    ['a relative CARGO_TARGET_DIR', () => ({ CARGO_TARGET_DIR: 'out' })],
  ])('is the same in %s for each checkout of one project', (_name, environment) => {
    const liveRoot = temporaryRoot();
    const [first, second] = [temporaryRoot(), temporaryRoot()].map((workspaceRoot) => {
      writeFiles(workspaceRoot, { 'crates/a/Cargo.toml': '' });
      const projectRoot = path.join(workspaceRoot, 'crates/a');
      const context = createRustContext({
        projectRoot,
        policy: { liveRoot: path.join(liveRoot, 'crates/a'), policyRoot: projectRoot },
        environment: environment(liveRoot),
      });
      return {
        targetDirectory: context.targetDirectory,
        shared: inWorkspaceBuild(context, { workspaceRoot, packages: [] }).targetDirectory,
      };
    });

    expect(second).toEqual(first);
    expect(first?.shared).not.toBe(first?.targetDirectory);
    expect(first?.targetDirectory.startsWith(liveRoot)).toBe(true);
  });
});
