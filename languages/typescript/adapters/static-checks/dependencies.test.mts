import { lstatSync, mkdirSync, symlinkSync, unlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { writeFileTree } from '../test-support/file-tree.mts';
import { realDirectoryMaker } from '../test-support/temporary-roots.mts';
import {
  dependencyPreparationMode,
  prepareSnapshotDependencies,
  removeSnapshotDependencies,
} from './dependencies.mts';

const temporaryDirectory = realDirectoryMaker(afterAll);

const hook = {
  language: 'typescript',
  manifests: ['manifest'],
  directory: 'deps',
  dependencyRoot: (root: string) => root,
  install: () => ({
    kind: 'installed',
    dependencyPath: '',
    memberPaths: [],
    localPackagePaths: [],
  }),
};

function folder(files: Readonly<Record<string, string>> = {}): string {
  const root = temporaryDirectory('nitpicker-dependencies-');
  writeFileTree(root, files);
  return root;
}

describe('preparing the dependencies of a snapshot', () => {
  it('compares binary manifests byte for byte', () => {
    const projectRoot = folder({ manifest: 'a\0\r\n' });
    const liveProjectRoot = folder({ manifest: 'a\0\n' });

    expect(dependencyPreparationMode({ projectRoot, liveProjectRoot, dependencyHook: hook })).toBe(
      'install',
    );
  });

  it('installs for other manifests and accepts the folder it installed', () => {
    const projectRoot = folder({ manifest: 'a' });
    const liveProjectRoot = folder({ manifest: 'b' });
    const request = { projectRoot, liveProjectRoot, dependencyHook: hook };

    expect(prepareSnapshotDependencies(request)).toEqual(hook.install());
    mkdirSync(path.join(projectRoot, 'deps'));
    expect(prepareSnapshotDependencies(request)).toBeUndefined();
  });

  it('takes the package of nitpicker as the live project by default', () => {
    const projectRoot = folder();
    mkdirSync(path.join(projectRoot, 'deps'));

    expect(
      prepareSnapshotDependencies({ projectRoot, dependencyHook: hook, reuseExisting: true }),
    ).toBeUndefined();
    expect(() =>
      prepareSnapshotDependencies({
        projectRoot: folder(),
        dependencyHook: { ...hook, directory: 'no-such-folder' },
      }),
    ).toThrow(/no-such-folder/u);
  });

  it('links nothing into the live project named by another spelling', () => {
    const liveProjectRoot = folder();

    expect(
      prepareSnapshotDependencies({
        projectRoot: `${liveProjectRoot}/`,
        liveProjectRoot,
        dependencyHook: hook,
      }),
    ).toBeUndefined();
  });
});

describe('removing the dependencies of a snapshot', () => {
  it('refuses what nitpicker did not prepare', () => {
    expect(() => {
      removeSnapshotDependencies({ kind: 'linked' });
    }).toThrow(new TypeError('The snapshot dependencies were not prepared by nitpicker'));
  });

  it('removes a link and skips a member that is gone', () => {
    const root = folder();
    const link = path.join(root, 'deps');
    symlinkSync(root, link);

    removeSnapshotDependencies({
      kind: 'linked',
      dependencyPath: link,
      dependencyRoot: root,
      memberPaths: [path.join(root, 'gone')],
    });

    expect(() => lstatSync(link)).toThrow(/^ENOENT/u);
  });

  it('refuses a member that is no longer a folder', () => {
    const root = folder({ member: '' });
    const link = path.join(root, 'deps');
    symlinkSync(root, link);
    const member = path.join(root, 'member');

    expect(() => {
      removeSnapshotDependencies({
        kind: 'linked',
        dependencyPath: link,
        dependencyRoot: root,
        memberPaths: [member],
      });
    }).toThrow(new Error(`Refusing to remove replaced member dependencies: ${member}`));
  });

  it.each(['installed', 'linked'])('refuses a replaced %s dependency path', (kind) => {
    const root = folder();
    const dependencyPath = path.join(root, 'deps');
    writeFileSync(dependencyPath, '');

    expect(() => {
      removeSnapshotDependencies({ kind, dependencyPath });
    }).toThrow(/^Refusing to remove replaced dependency (?:directory|link): /u);
    unlinkSync(dependencyPath);
    symlinkSync(root, dependencyPath);
    expect(() => {
      removeSnapshotDependencies({ kind, dependencyPath });
    }).toThrow(/^Refusing to remove replaced dependency (?:directory|link): /u);
  });
});
