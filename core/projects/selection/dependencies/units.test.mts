import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { nxUnit } from './javascript.mts';
import { jvmUnit } from './jvm.mts';
import { pythonUnit } from './python.mts';
import { typescriptUnit } from './typescript.mts';

const git = useGitFixtures();

function folder(files: Record<string, string>): string {
  const root = git.temporaryRoot('nitpicker-units-');
  writeFiles(root, files);
  return root;
}

describe('the dependency units of a folder', () => {
  it('names an Nx project from its folder and ignores a list that is not one', () => {
    const root = folder({ 'app/project.json': '{"implicitDependencies":"ui"}' });

    expect(nxUnit(path.join(root, 'app'))).toEqual({ names: ['nx:app'], needs: [], folders: [] });
  });

  it('takes the name and the implicit dependencies an Nx project declares', () => {
    const root = folder({
      'project.json': '{"name":"app","implicitDependencies":["ui","!x",3]}',
    });

    expect(nxUnit(root)).toEqual({ names: ['nx:app'], needs: ['nx:ui'], folders: [] });
  });

  it('normalises the name a python project declares', () => {
    const root = folder({ 'pyproject.toml': '[project]\nname = "My_App"\n' });

    expect(pythonUnit(root)?.names).toEqual(['pypi:my-app']);
  });

  it('needs what a Maven build depends on and what its catalog aliases name', () => {
    const root = folder({
      'pom.xml':
        '<project><groupId>g</groupId><artifactId>a</artifactId><dependencies>' +
        '<dependency><groupId>x</groupId><artifactId>y</artifactId></dependency>' +
        '</dependencies></project>',
      'lib/build.gradle': 'implementation(libs.used)',
      'lib/gradle/libs.versions.toml': '[libraries]\nused = { module = "p:q" }\n',
    });

    expect([jvmUnit(root).needs, jvmUnit(path.join(root, 'lib')).needs]).toEqual([
      ['maven:x:y'],
      ['maven:p:q'],
    ]);
  });

  it('has no name for a python project that declares none', () => {
    expect(pythonUnit(folder({ 'pyproject.toml': '[tool.uv]\n' }))).toEqual({
      names: [],
      needs: [],
      folders: [],
    });
  });

  it('follows references to a config file and paths to the folder itself', () => {
    const root = folder({
      'app/tsconfig.json': JSON.stringify({
        compilerOptions: {
          types: [],
          lib: ['ES2022'],
          paths: { '@self/*': ['./*'], '@bad/*': 'x' },
        },
        references: [{ path: '../lib/tsconfig.json' }, { path: '../other' }],
        files: ['a.ts'],
      }),
      'app/a.ts': "import '@self/a';\nimport '@bad/a';\n",
    });

    expect(typescriptUnit(path.join(root, 'app'))?.folders).toEqual(['.', '../lib', '../other']);
  });

  it('skips a Maven dependency without both coordinates and an unused catalog alias', () => {
    const root = folder({
      'pom.xml':
        '<project><groupId>g</groupId><artifactId>a</artifactId><dependencies>' +
        '<dependency><artifactId>only</artifactId></dependency>' +
        '<dependency><groupId>only</groupId></dependency>' +
        '</dependencies></project>',
      'lib/build.gradle': '',
      'lib/gradle/libs.versions.toml': '[libraries]\nunused = { module = "x:y" }\n',
    });

    expect([jvmUnit(root).needs, jvmUnit(path.join(root, 'lib')).needs]).toEqual([[], []]);
  });
});
