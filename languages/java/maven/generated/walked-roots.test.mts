import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { lintedRoots, walkedRoots } from './walked-roots.mts';

describe('walked roots', () => {
  const { temporaryRoot } = useGitFixtures();

  function moduleWith(files: readonly string[]): string {
    const basedir = temporaryRoot('nitpicker-walked-roots-');
    for (const file of files) {
      const target = path.join(basedir, file);
      mkdirSync(path.dirname(target), { recursive: true });
      writeFileSync(target, '');
    }
    return basedir;
  }

  const under = (basedir: string, found: readonly string[]): string[] =>
    found.map((root) => path.relative(basedir, root));

  it('reads a root that is the module folder as the entries beside the build and test folders', () => {
    const basedir = moduleWith([
      'Main.java',
      'pom.xml',
      '.git/HEAD',
      'demo/Orders.java',
      'tests/OrdersTest.java',
      'target/generated-sources/Made.java',
    ]);
    const module = {
      basedir,
      sourceRoots: [basedir],
      testSourceRoots: [path.join(basedir, 'tests')],
    };
    expect(under(basedir, walkedRoots(module, module.sourceRoots))).toEqual(['Main.java', 'demo']);
    expect(under(basedir, walkedRoots(module, module.testSourceRoots))).toEqual(['tests']);
  });

  it('leaves out the build folders of the other projects that Gradle named', () => {
    const basedir = moduleWith(['demo/A.java', 'sub/build/made/B.java', 'sub/src/C.java']);
    const answered = { buildFolders: [path.join(basedir, 'sub/build')] };

    expect(under(basedir, walkedRoots({ basedir, answered }, [basedir]))).toEqual([
      'demo',
      'sub/src',
    ]);
  });

  it('opens only the folders that lead to a nested source folder', () => {
    const basedir = moduleWith([
      'src/app/App.java',
      'src/deep/tests/T.java',
      'src/deep/lib/L.java',
    ]);
    const module = {
      basedir,
      sourceRoots: [path.join(basedir, 'src')],
      testSourceRoots: [path.join(basedir, 'src/deep/tests')],
    };
    expect(under(basedir, walkedRoots(module, module.sourceRoots))).toEqual([
      path.join('src', 'app'),
      path.join('src', 'deep', 'lib'),
    ]);
  });

  it('keeps separate and missing roots as they are', () => {
    const basedir = moduleWith(['src/main/java/A.java']);
    const roots = ['src/main/java', 'src/gone'].map((root) => path.join(basedir, root));
    expect(walkedRoots({ basedir, sourceRoots: roots }, roots)).toEqual(roots);
  });

  it('leaves out generated roots before opening the others', () => {
    const basedir = moduleWith(['demo/A.java', 'target/generated-sources/x/B.java']);
    const roots = [basedir, path.join(basedir, 'target/generated-sources/x')];
    const module = { basedir, sourceRoots: roots };
    expect(under(basedir, lintedRoots(module, roots, undefined))).toEqual(['demo']);
    expect(under(basedir, lintedRoots(module, roots, { generated: { analyze: true } }))).toEqual([
      'demo',
      path.join('target', 'generated-sources', 'x'),
    ]);
  });
});
