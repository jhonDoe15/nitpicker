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
  ])(
    'is its own in %s, and the one of the workspace for the lint and test builds',
    (_name, environment) => {
      const { a, b, top, workspace } = contexts(environment);

      expect(new Set([a, b, top].map(({ targetDirectory }) => targetDirectory)).size).toBe(3);
      const beside = path.dirname(top.targetDirectory);
      for (const builds of ['checks', 'tests'] as const) {
        const folders = [a, b, top].map(
          (context) => inWorkspaceBuild(context, workspace, builds).targetDirectory,
        );
        expect(folders).toEqual(Array.from({ length: 3 }, () => path.join(beside, builds)));
      }
    },
  );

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

  it.each(['.cargo/config.toml', 'crates/.cargo/config'])(
    'is another one for a snapshot with other settings in %s',
    (file) => {
      const liveRoot = temporaryRoot();
      const workspaceRoot = temporaryRoot();
      writeFiles(liveRoot, { 'crates/a/Cargo.toml': '', [file]: '[env]\nLIMIT = "1"\n' });
      writeFiles(workspaceRoot, { 'crates/a/Cargo.toml': '', [file]: '[env]\nLIMIT = "2"\n' });
      const context = createRustContext({
        projectRoot: path.join(workspaceRoot, 'crates/a'),
        policy: { liveRoot: path.join(liveRoot, 'crates/a'), snapshot: 'base' },
        environment: { CARGO_TARGET_DIR: path.join(liveRoot, 'out') },
      });

      const shared = inWorkspaceBuild(context, { workspaceRoot, packages: [] }, 'tests');

      expect(path.basename(shared.targetDirectory)).toBe('tests-base');
    },
  );
});
