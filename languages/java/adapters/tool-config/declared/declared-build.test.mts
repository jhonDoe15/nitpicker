import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../../../core/diff/git/test-support/fixture-files.mts';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import { gradlePath, mavenPath, readDeclaredBuild } from './declared-build.mts';
import {
  declaredToolDigest,
  directorySource,
  spotbugsDeclarations,
  sourceOf,
} from './test-support/declared-views.mts';

const projectWith = useTempProjects('nitpicker-declared-build-');

describe('the build files read from a project directory', () => {
  it('walks build logic sources, but no other sources, tests, resources, hidden or nested work trees', () => {
    const root = projectWith({});
    writeFiles(root, {
      'build.gradle': '',
      '.cache/build.gradle': '',
      'node_modules/build.gradle': '',
      'app/src/main/java/A.java': '',
      'nested/.git': '',
      'nested/build.gradle': '',
      'build-logic/src/main/groovy/convention.gradle': '',
      'build-logic/src/main/resources/r.properties': '',
      'build-logic/src/integrationTest/groovy/t.gradle': '',
    });

    expect(directorySource(root).paths().toSorted()).toEqual([
      'build-logic/src/main/groovy/convention.gradle',
      'build.gradle',
    ]);
  });

  it('leaves out a file that is missing or too large to be a build file', () => {
    const root = projectWith({ 'build.gradle': 'a', 'big.gradle': 'x'.repeat(512 * 1024 + 1) });
    const read = directorySource(root).readMany(['build.gradle', 'big.gradle', 'gone.gradle']);

    expect([...read.keys()]).toEqual(['build.gradle']);
  });

  it('resolves the paths of a build logic script from the project root', () => {
    const build = readDeclaredBuild(
      sourceOf({ 'buildSrc/build.gradle': 'a()\n', 'app/build.gradle': 'b()\n' }),
    );

    expect(Object.fromEntries(build.scripts.map((s) => [s.file, s.directory]))).toEqual({
      'buildSrc/build.gradle': '.',
      'app/build.gradle': 'app',
    });
  });
});

describe('the paths a build writes', () => {
  it('names no Gradle path that leaves the project or is not a literal', () => {
    expect(
      ['file("../outside.xml")', 'file(filterFile)', 'file("config/a.xml")'].map((value) =>
        gradlePath({ value, directory: 'app' }),
      ),
    ).toEqual([undefined, undefined, 'app/config/a.xml']);
  });

  it('names no Maven path with an unknown property or on the classpath', () => {
    const pom = { file: 'app/pom.xml', directory: 'app' };

    expect(
      ['${unknown}/a.xml', 'classpath:a.xml', 'config/a.xml'].map((text) =>
        mavenPath([pom], pom, text),
      ),
    ).toEqual([undefined, undefined, 'app/config/a.xml']);
  });

  it('declares nothing from a pom that is not XML', () => {
    const build = readDeclaredBuild(sourceOf({ 'pom.xml': '<project><build></project>' }));

    expect([build.poms[0]?.failure === undefined, spotbugsDeclarations(build)]).toEqual([
      false,
      [],
    ]);
  });
});

describe('declaredToolDigest of settings that are not a list', () => {
  it('digests the retry counts as they are', () => {
    const root = projectWith({ 'build.gradle': 'test { retry { maxRetries = 2 } }\n' });

    expect(declaredToolDigest({ tests: ['project'] }, root)).toBe(
      JSON.stringify([['tests', { maxRetries: 2 }, []]]),
    );
  });
});
