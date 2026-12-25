import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import {
  inModule,
  liesInProject,
  ownFilesOf,
  liesUnderRoot,
  rootsScope,
  underRoot,
} from './module-path.mts';

describe('inModule', () => {
  it('puts a module-relative path under the module path, and leaves a root module path alone', () => {
    expect(inModule('core', 'src/test/java/A.java')).toBe('core/src/test/java/A.java');
    expect(inModule('services/core', '.')).toBe('services/core');
    expect(inModule('services/core', '')).toBe('services/core');
    expect(inModule('', 'src/A.java')).toBe('src/A.java');
    expect(inModule(undefined, '.')).toBe('.');
  });
});

describe('a source root', () => {
  it.each(['', '.'])('that is the whole folder ("%s") adds nothing to its files', (root) => {
    expect(underRoot(root, 'demo/A.java')).toBe('demo/A.java');
    expect(liesUnderRoot(root, 'demo/A.java')).toBe(true);
  });

  it('that is a subfolder prefixes its files, and holds no file of a longer name', () => {
    expect(underRoot('src', 'demo/A.java')).toBe('src/demo/A.java');
    expect(liesUnderRoot('src', 'src/demo/A.java')).toBe(true);
    expect(liesUnderRoot('src', 'srcs/A.java')).toBe(false);
  });
});

describe('rootsScope', () => {
  it('lists each source root once, reads a root equal to the module as the whole module', () => {
    expect(rootsScope(['src/main/java', 'src/test/java', 'src/main/java'])).toEqual([
      'src/main/java',
      'src/test/java',
    ]);
    expect(rootsScope(['', 'src/test/java'])).toEqual(['.', 'src/test/java']);
    expect(rootsScope(['./', 'src\\main\\java\\'])).toEqual(['.', 'src/main/java']);
    expect(rootsScope([])).toEqual(['.']);
  });

  it('leaves out roots outside the project, and scopes nothing when none is left', () => {
    expect(
      rootsScope(['app/src/main/java', '../shared/src/main/java'], { moduleDir: 'app' }),
    ).toEqual(['app/src/main/java']);
    expect(
      rootsScope(['../shared/src', '/opt/src', 'C:/src', '\\\\host\\src', '..'], {
        moduleDir: 'app',
      }),
    ).toEqual([]);
    expect(rootsScope(['../x/src/main/java'], { moduleDir: '../x' })).toEqual([]);
  });

  it('scopes a module without source roots to its folder when that lies in the project', () => {
    expect(rootsScope([], { moduleDir: 'services/app' })).toEqual(['services/app']);
    expect(rootsScope([], { moduleDir: '' })).toEqual(['.']);
    expect(rootsScope([], { modulePath: 'platform' })).toEqual(['platform']);
    expect(rootsScope([], { moduleDir: '/abs/module' })).toEqual([]);
    expect(rootsScope([], { moduleDir: '../x' })).toEqual([]);
  });

  it('places module-relative roots under the module path before it filters them', () => {
    expect(
      rootsScope(['src/main/java', '../shared/src', '../../outside/src'], { modulePath: 'app' }),
    ).toEqual(['app/src/main/java', 'shared/src']);
    expect(rootsScope(['./', '..\\common\\src\\'], { modulePath: 'services/app' })).toEqual([
      'services/app',
      'services/common/src',
    ]);
    expect(rootsScope(['/opt/src', '../../shared/src'], { modulePath: 'platform' })).toEqual([]);
  });
});

describe('liesInProject', () => {
  it('places a module-relative path under the module path before it checks it', () => {
    expect(
      ['.', 'src/A.java', '../shared/A.java', '../../x/A.java', '/opt/A.java'].map((file) =>
        liesInProject(file, { modulePath: 'app' }),
      ),
    ).toEqual([true, true, true, false, false]);
    expect(liesInProject('../x/A.java')).toBe(false);
  });
});

describe('ownFilesOf', () => {
  const project = useTempProjects('nitpicker-own-files-');
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it.each([
    { root: '', file: 'demo/A.java', own: true },
    { root: '.', file: 'tests/T.java', own: false },
    { root: '.', file: 'build/generated/G.java', own: false },
    { root: 'tests', file: 'tests/T.java', own: true },
    { root: 'src', file: 'src/build/B.java', own: true },
    { root: 'src', file: 'src/test/T.java', own: false },
    { root: 'app', file: 'app/target/G.java', own: false },
    { root: 'app', file: 'app/targets/T.java', own: true },
  ])('is $own for $file under "$root"', ({ root, file, own }) => {
    const isOwn = ownFilesOf(project({ 'app/pom.xml': '' }), ['tests', 'src/test', ''])(root);
    expect(isOwn(file)).toBe(own);
  });

  it('knows the other roots of a project in the root folder of the file system', () => {
    const { root } = path.parse(import.meta.dirname);
    const isOwn = ownFilesOf(root, ['tests'])('.');

    expect([isOwn('tests/T.java'), isOwn('demo/A.java')]).toEqual([false, true]);
  });

  it('resolves each root of a large build a fixed number of times', () => {
    const roots = Array.from({ length: 300 }, (_, at) => `module-${String(at)}/src/main/java`);
    const resolved = vi.spyOn(path, 'resolve');
    const related = vi.spyOn(path, 'relative');

    const ownFiles = ownFilesOf(project({}), roots);
    const own = roots.filter((root) => ownFiles(root)(`${root}/A.java`));

    expect(own).toHaveLength(roots.length);
    expect(resolved.mock.calls.length + related.mock.calls.length).toBeLessThan(5 * roots.length);
  });
});
