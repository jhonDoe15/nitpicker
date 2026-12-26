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
  describe.each([
    ['the cache', (root: string) => ({ XDG_CACHE_HOME: path.join(root, '.cache') })],
    ['CARGO_TARGET_DIR', (root: string) => ({ CARGO_TARGET_DIR: path.join(root, 'out') })],
    ['a relative CARGO_TARGET_DIR', () => ({ CARGO_TARGET_DIR: 'out' })],
  ])('in %s', (_name, environment) => {
    it('is its own', () => {
      const { a, b, top } = contexts(environment);

      expect(new Set([a, b, top].map(({ targetDirectory }) => targetDirectory)).size).toBe(3);
    });

    it.each(['checks', 'tests'] as const)('is the one of the workspace for the %s', (builds) => {
      const { a, b, top, workspace } = contexts(environment);

      const folders = [a, b, top].map(
        (context) => inWorkspaceBuild(context, workspace, builds).targetDirectory,
      );

      const shared = path.join(path.dirname(top.targetDirectory), builds);
      expect(folders).toEqual([shared, shared, shared]);
    });
  });

  it.each([
    ['the cache', (root: string) => ({ XDG_CACHE_HOME: path.join(root, '.cache') })],
    ['a relative CARGO_TARGET_DIR', () => ({ CARGO_TARGET_DIR: 'out' })],
  ])('is the same in %s for each checkout of one project', (_name, environment) => {
    const liveRoot = temporaryRoot();
    const [first, second, base] = ['head', 'head', 'base'].map((snapshot) => {
      const workspaceRoot = temporaryRoot();
      writeFiles(workspaceRoot, { 'crates/a/Cargo.toml': '' });
      const projectRoot = path.join(workspaceRoot, 'crates/a');
      const context = createRustContext({
        projectRoot,
        policy: { liveRoot: path.join(liveRoot, 'crates/a'), policyRoot: projectRoot, snapshot },
        environment: environment(liveRoot),
      });
      return {
        targetDirectory: context.targetDirectory,
        shared: inWorkspaceBuild(context, { workspaceRoot, packages: [] }, 'checks')
          .targetDirectory,
      };
    });

    expect(second).toEqual(first);
    expect(base?.shared).toBe(first?.shared);
    expect(base?.targetDirectory).not.toBe(first?.targetDirectory);
    expect(first?.shared).not.toBe(first?.targetDirectory);
    expect(first?.targetDirectory.startsWith(liveRoot)).toBe(true);
  });

  it.each([
    ['.cargo/config.toml', '[env]\nLIMIT = "1"\n', '[env]\nLIMIT = "2"\n', 'tests-base'],
    ['rust/crates/.cargo/config', '[env]\nLIMIT = "1"\n', '', 'tests-base'],
    ['rust/.cargo/config.toml', 'include = ["a.toml"]', 'include = ["a.toml"]', 'tests-base'],
    ['.cargo/config.toml', 'A = { value = "a", relative = true }', undefined, 'tests-base'],
    ['.cargo/config.toml', '[env]\nLIMIT = "1"\n', '[env]\nLIMIT = "1"\n', 'tests'],
  ])('for a snapshot with %s %j instead of %j is %s', (file, snapshot, live = snapshot, name) => {
    const [liveRoot, checkout] = [live, snapshot].map((settings) => {
      const root = temporaryRoot();
      writeFiles(root, { '.git/HEAD': '', 'rust/crates/a/Cargo.toml': '', [file]: settings });
      return path.join(root, 'rust');
    });
    if (liveRoot === undefined || checkout === undefined) {
      throw new Error('expected two checkouts');
    }
    const context = createRustContext({
      projectRoot: path.join(checkout, 'crates/a'),
      policy: { liveRoot: path.join(liveRoot, 'crates/a'), snapshot: 'base' },
      environment: { CARGO_TARGET_DIR: path.join(liveRoot, 'out') },
    });

    const shared = inWorkspaceBuild(context, { workspaceRoot: checkout, packages: [] }, 'tests');

    expect(path.basename(shared.targetDirectory)).toBe(name);
  });
});
