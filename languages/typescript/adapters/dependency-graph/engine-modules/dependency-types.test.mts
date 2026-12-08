import { mkdtempSync, realpathSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../../test-support/file-tree.mts';
import {
  dependencyTypesOf,
  isExternalModule,
  packageRoot,
  patternTest,
} from './dependency-types.mts';
import { manifestCache, manifestFor, mergedManifests } from './manifests.mts';

const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-dependency-types-')));

writeFileTree(root, {
  'package.json': JSON.stringify({
    workspaces: ['packages/*'],
    dependencies: { far: '1' },
    bundleDependencies: true,
  }),
  'packages/a/package.json': JSON.stringify({ dependencies: { near: '1' } }),
  'packages/broken/package.json': '{',
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function manifestOf(relative: string, combined: boolean): unknown {
  return manifestFor(
    { fileDirectory: path.join(root, relative), baseDirectory: root },
    combined,
    manifestCache(),
  );
}

function context(manifest: unknown) {
  return {
    manifest,
    resolveOptions: {},
    baseDirectory: root,
    transpileOptions: {},
    matches: patternTest(),
  };
}

function typesOf(name: string, resolved: string, manifest: unknown): unknown[] {
  return dependencyTypesOf(
    { resolved, coreModule: false, couldNotResolve: false, dependencyTypes: ['import'] },
    name,
    context(manifest),
  );
}

describe('dependency types of resolved names', () => {
  it('reads the closest manifest and stops at one that does not parse', () => {
    expect(manifestOf('packages/a/src', false)).toEqual({
      dependencies: { near: '1' },
    });
    expect(manifestOf('packages/broken/src', false)).toBeUndefined();
  });

  it('lists every dependency as bundled when the manifest bundles them all', () => {
    const manifest = manifestOf('src', false);

    expect(typesOf('far', 'node_modules/far/index.js', manifest)).toEqual([
      'npm',
      'npm-bundled',
      'import',
    ]);
  });

  it('merges manifests from the file up to the base folder, the closest one winning', () => {
    const manifest = manifestOf('packages/a/src', true);

    expect(typesOf('near', 'node_modules/near/index.js', manifest)).toEqual(['npm', 'import']);
    expect(typesOf('far', 'node_modules/far/index.js', manifest)).toEqual([
      'npm',
      'npm-bundled',
      'import',
    ]);
    expect(typesOf('a', 'packages/a/index.ts', manifest)).toEqual([
      'aliased',
      'aliased-workspace',
      'local',
      'import',
    ]);
  });

  it('fails on a workspaces object in the closest manifest, as dependency-cruiser does', () => {
    expect(() => mergedManifests({ workspaces: { packages: ['a'] } }, {})).toThrow(TypeError);
  });

  it('tells external modules and package roots apart', () => {
    expect(isExternalModule('node_modules/x/index.js')).toBe(true);
    expect(isExternalModule('src/x.ts', [path.join(root, 'src')], root)).toBe(true);
    expect(isExternalModule('', ['node_modules'])).toBe(false);
    expect(packageRoot('@scope/name/deep')).toBe('@scope/name');
    expect(packageRoot('@scope')).toBe('@scope');
    expect(packageRoot('name/deep')).toBe('name');
  });

  it('marks unresolved names unknown and names outside module folders undetermined', () => {
    const unresolved = dependencyTypesOf(
      { resolved: 'gone', coreModule: false, couldNotResolve: true },
      'gone',
      context(undefined),
    );

    expect(unresolved).toEqual(['unknown']);
    expect(typesOf('odd', 'vendor/odd.js', null)).toEqual(['undetermined', 'import']);
  });
});
