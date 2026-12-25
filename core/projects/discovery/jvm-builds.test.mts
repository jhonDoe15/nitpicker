import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../diff/git/test-support/git-repository.mts';
import { gradleComposite, uncheckedGradleCode } from './jvm-builds.mts';
import { listRepositoryFiles } from './repository-files.mts';

const git = useGitFixtures();

const SERVICE = {
  'svc/settings.gradle': '',
  'svc/src/main/java/App.java': 'class App {}\n',
};

function read(files: Record<string, string>) {
  const { root } = git.createGitRepository(files, { prefix: 'nitpicker-gradle-' });
  const listed = listRepositoryFiles(root);
  return {
    projects: gradleComposite(root, listed).members.map(({ path }) => path),
    unchecked: uncheckedGradleCode(root, listed),
  };
}

function composite(files: Record<string, string>, settings = "includeBuild 'svc'\n") {
  return read({ 'settings.gradle': settings, ...SERVICE, ...files });
}

describe('a top Gradle build beside its included builds', () => {
  it.each([
    ['documentation samples', 'docs/samples/src/B.java', {}],
    ['test data', 'testdata/x/src/A.java', {}],
    ['test resources', 'src/test/resources/fixture/src/A.java', {}],
    ['ignored files', 'gen/src/A.java', { '.gitignore': 'gen/\n' }],
    ['a fixture module', 'fixtures/demo/A.java', { 'fixtures/demo/build.gradle': '' }],
  ])('does not join for %s', (_case, file, extra) => {
    expect(composite({ [file]: 'class A {}\n', ...extra })).toEqual({
      projects: ['svc'],
      unchecked: [],
    });
  });

  it('joins for a module that has only tests', () => {
    expect(composite({ 'app/src/test/java/A.java': 'class A {}\n' }).projects).toEqual([
      '.',
      'svc',
    ]);
  });
});

describe('Gradle code no project checks', () => {
  it('names an included build without a settings file', () => {
    const result = read({
      'settings.gradle': "includeBuild 'lib'\n",
      'lib/build.gradle': '',
      'lib/src/main/java/Lib.java': 'class Lib {}\n',
    });

    expect(result).toEqual({ projects: [], unchecked: ['lib'] });
  });

  it('names a build that an included build includes', () => {
    const result = composite({
      'svc/settings.gradle': "includeBuild 'inner'\n",
      'svc/inner/settings.gradle': '',
      'svc/inner/src/main/java/In.java': 'class In {}\n',
    });

    expect(result).toEqual({ projects: ['svc'], unchecked: ['svc/inner'] });
  });

  it.each([
    ['its own source folder', { 'source/p/M.java': 'class M {}\n' }],
    ['a module with a renamed build file', { 'source/source.gradle.kts': '', 'source/M.java': '' }],
  ])('names the folders of %s', (_case, files) => {
    expect(composite(files)).toEqual({ projects: ['svc'], unchecked: ['source'] });
  });

  it('names nothing when the top build joins', () => {
    const result = composite({
      'app/src/main/java/A.java': 'class A {}\n',
      'source/M.java': 'class M {}\n',
    });

    expect(result).toEqual({ projects: ['.', 'svc'], unchecked: [] });
  });
});
