import { describe, expect, it } from 'vitest';
import { readWorkspace } from './cargo-metadata.mts';
import type { RustContext } from '../rust-types.mts';

function contextReplying(stdout: string): RustContext {
  return {
    projectRoot: '/work',
    liveRoot: '/work',
    environment: {},
    spawn: () => ({ status: 0, stdout, stderr: '' }),
    timeoutMs: 1000,
    targetDirectory: '/cache/head',
    snapshot: 'head',
  };
}

describe('readWorkspace', () => {
  it('reads every package when cargo lists no workspace members, 2015 when a package names no edition', () => {
    const metadata = {
      workspace_root: '/work',
      packages: [
        { id: 'a', name: 'a', manifest_path: '/work/a/Cargo.toml', edition: '', targets: [] },
        {
          id: 'b',
          dependencies: [],
          name: 'b',
          manifest_path: '/work/b/Cargo.toml',
          edition: '2024',
          targets: [{ kind: ['bin'], src_path: '/work/b/src/main.rs' }],
        },
      ],
    };

    expect(readWorkspace(contextReplying(JSON.stringify(metadata)))).toEqual({
      workspaceRoot: '/work',
      packages: [
        {
          name: 'a',
          dependencyFree: false,
          manifestPath: '/work/a/Cargo.toml',
          edition: '2015',
          targets: [],
        },
        {
          name: 'b',
          dependencyFree: true,
          manifestPath: '/work/b/Cargo.toml',
          edition: '2024',
          targets: [{ kinds: ['bin'], srcPath: '/work/b/src/main.rs' }],
        },
      ],
    });
  });
});

it('keeps the dependency and feature declarations for planning shared clippy runs', () => {
  const features = { default: ['logging'], logging: [] };
  const dependencies = [{ name: 'common', features: ['extra'] }];
  const metadata = { packages: [{ name: 'app', features, dependencies }] };
  const workspace = readWorkspace(contextReplying(JSON.stringify(metadata)));
  expect(workspace.packages[0]?.featureInputs).toEqual({ features, dependencies });
});
