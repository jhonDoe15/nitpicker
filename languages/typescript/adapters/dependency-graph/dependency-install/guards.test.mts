import path from 'node:path';
import { afterAll, afterEach, describe, expect, it, vi } from 'vitest';
import { writeFileTree } from '../../test-support/file-tree.mts';
import { realDirectoryMaker } from '../../test-support/temporary-roots.mts';
import { prepareLocalPackages } from '../local-packages.mts';
import { installInvocation } from './commands.mts';
import { containedPath } from './contained-path.mts';
import { lockfilesOf } from './detect.mts';
import { installDependencies } from './install.mts';
import { installFakeManagers } from './test-support/fake-package-binaries.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

afterEach(() => {
  vi.unstubAllEnvs();
});

describe('the guards of a dependency install', () => {
  it.each(['..', '../outside', '/elsewhere'])('refuses the path %s', (relative) => {
    expect(() => containedPath('/project', relative)).toThrow(
      new Error(`Path leaves its base directory: ${relative}`),
    );
  });

  it('knows no lockfile for an unknown manager', () => {
    expect(lockfilesOf('cargo')).toEqual([]);
  });

  it('refuses to install with an unknown manager', () => {
    expect(() => installInvocation({ name: 'cargo' })).toThrow(
      new Error('Unknown package manager: cargo'),
    );
  });

  it('finds no local packages in a folder without a manifest', () => {
    const root = temporaryDirectory('nitpicker-no-manifest-');

    expect(prepareLocalPackages(root, undefined)).toEqual({ copied: [], missing: [] });
  });

  it('takes a dependency whose specifier is not text for no local package', () => {
    const root = temporaryDirectory('nitpicker-numeric-specifier-');
    writeFileTree(root, {
      'package.json': JSON.stringify({ dependencies: { one: 1, two: 'file:../gone' } }),
    });

    expect(prepareLocalPackages(root, undefined)).toEqual({
      copied: [],
      missing: [path.join('..', 'gone')],
    });
  });

  it('gives the reason the manager could not be started', () => {
    const folder = temporaryDirectory('nitpicker-no-folder-');
    writeFileTree(folder, { project: '' });

    const root = path.join(folder, 'project');

    expect(installDependencies({ name: 'npm', root }, 'linux')).toEqual({
      ok: false,
      detail: 'spawnSync env ENOTDIR',
    });
  });

  it('says that the manager printed more than nitpicker keeps', () => {
    const root = temporaryDirectory('nitpicker-loud-install-');
    const binaries = installFakeManagers(path.join(root, 'bin'));
    writeFileTree(root, { 'bin/npm': '#!/bin/sh\nexec head -c 53000000 /dev/zero\n' });
    vi.stubEnv('PATH', `${binaries}${path.delimiter}${process.env['PATH'] ?? ''}`);

    expect(installDependencies({ name: 'npm', root }, 'linux')).toEqual({
      ok: false,
      detail: 'printed more output than nitpicker keeps',
    });
  });
});
