import { mkdirSync, realpathSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../../../core/test-support/temporary-roots.mts';
import { analyzeRustSnapshot } from '../../rust-runner.mts';
import { canReuseBuild } from './reusable-build.mts';
import { runProjectsEnvironment } from '../../../../../shared/processes/run-projects/run-projects.mts';
import { replyingContext } from '../../test-support/cargo-messages.mts';

const temporaryRoot = temporaryRootMaker('rust-reusable-');

const MEMBER = { id: 'path+file:///tmp/head#shop@0.1.0', source: null };
const REGISTRY = { id: 'itoa', source: 'registry+https://github.com/rust-lang/crates.io-index' };
const BY_PATH = { id: 'path+file:///tmp/head/helper#0.1.0', source: null };

function reusable(
  packages: readonly object[],
  { liveRoot = '/work', status = 0 }: { liveRoot?: string; status?: number } = {},
): boolean {
  const stdout = JSON.stringify({ packages, workspace_members: [MEMBER.id] });
  const { context } = replyingContext('/tmp/head', { status, stdout, stderr: '' });
  return canReuseBuild({ ...context, liveRoot });
}

describe('canReuseBuild', () => {
  it('is so when everything but the workspace members comes from a registry or Git', () => {
    expect(reusable([MEMBER, REGISTRY])).toBe(true);
  });

  it('is not so when a package that is no member is built by path', () => {
    expect(reusable([MEMBER, REGISTRY, BY_PATH])).toBe(false);
  });

  it('is not so when cargo cannot name the packages', () => {
    expect(reusable([MEMBER], { status: 101 })).toBe(false);
  });

  it('is always so for the project itself, whose path stays the same', () => {
    expect(reusable([MEMBER, BY_PATH], { liveRoot: '/tmp/head' })).toBe(true);
  });
});

describe('the packages of one workspace in one run', () => {
  function resolves(members: readonly string[], setup?: string): number {
    const root = realpathSync(temporaryRoot());
    const environment = { XDG_CACHE_HOME: root, ...runProjectsEnvironment(members) };
    const packages = JSON.stringify({ packages: [], workspace_members: [] });
    const workspace = JSON.stringify({ workspace_root: root, packages: [], workspace_members: [] });
    let resolved = 0;
    for (const member of members) {
      const projectRoot = path.join(root, member);
      mkdirSync(projectRoot, { recursive: true });
      if (member === setup) {
        writeFileSync(path.join(projectRoot, 'rust-toolchain'), 'stable');
      }
      canReuseBuild({
        projectRoot,
        liveRoot: path.join(root, 'live', member),
        environment,
        targetDirectory: path.join(root, 'target'),
        snapshot: 'head',
        timeoutMs: 1000,
        spawn: (_program, args) => {
          resolved += args.includes('--no-deps') ? 0 : 1;
          return {
            status: 0,
            stdout: args.includes('--no-deps') ? workspace : packages,
            stderr: '',
          };
        },
      });
    }
    return resolved;
  }

  it('resolve its dependency graph once', () => {
    expect(resolves(['one', 'two', 'three'])).toBe(1);
  });

  it('and the package at the workspace root shares it too', () => {
    expect(resolves(['.', 'one', 'two'])).toBe(1);
  });

  it('but for a package with its own toolchain, which resolves it itself', () => {
    expect(resolves(['one', 'two', 'three'], 'two')).toBe(2);
  });
});

describe('the build folder of a run', () => {
  function builtIn(projectRoot: string, liveRoot: string, stdout: string): unknown {
    const folders: unknown[] = [];
    analyzeRustSnapshot({
      projectRoot,
      policy: { liveRoot },
      environment: { XDG_CACHE_HOME: liveRoot },
      spawn: (_program, _args, { env }) => {
        folders.push(env?.['CARGO_TARGET_DIR']);
        return { status: 0, stdout, stderr: '' };
      },
    });
    return folders[1];
  }

  it.each([
    ['one for all checkouts', REGISTRY, 1],
    ['one for each checkout when a package is built by path', BY_PATH, 2],
  ])('is %s', (_name, entry, folders) => {
    const liveRoot = temporaryRoot();
    const stdout = JSON.stringify({ packages: [entry], workspace_members: ['shop'] });

    const built = [temporaryRoot(), temporaryRoot()].map((root) => builtIn(root, liveRoot, stdout));

    expect(new Set(built).size).toBe(folders);
  });
});
