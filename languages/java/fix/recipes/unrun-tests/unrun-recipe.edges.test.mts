import { describe, expect, it } from 'vitest';
import { recipeProject } from '../source/test-support/recipe-project.mts';
import { unrunTestsRecipe } from './unrun-recipe.mts';
import {
  GRADLE_GROOVY,
  GRADLE_KTS,
  GROOVY_TASK,
  KTS_TASK,
  ORDER_IT,
  POM,
  RULE,
  SET_TEST_PATH,
} from './test-support/unrun-sources.mts';

const ACCEPTED = /\.(?:java|kt)$|(?:^|\/)build\.gradle(?:\.kts)?$/u;
const PLAIN_TEST = 'package shop;\n\nclass OrderTest {\n  @Test\n  void places() {}\n}\n';
const PLATFORM = '    useJUnitPlatform()\n';

function run(files: Record<string, string>) {
  const { result, read } = recipeProject({ files, rule: RULE, accepted: ACCEPTED });
  const notes = result.notes.map((note) => note.replace(/^.*?: left as is, /u, ''));
  return { notes, fixed: result.fixedFindings, read };
}

describe('the test task of a source set', () => {
  it.each([
    ['Kotlin', 'build.gradle.kts', GRADLE_KTS, KTS_TASK],
    ['Groovy', 'build.gradle', GRADLE_GROOVY, GROOVY_TASK],
  ])('leaves the JUnit Platform out of a %s build without it', (_dsl, name, build, task) => {
    const { read } = run({ [name]: build, [SET_TEST_PATH]: PLAIN_TEST });

    expect(read(name)).toBe(build + task.replace(PLATFORM, ''));
  });

  it('follows a build file that does not end in a newline, once for every class', () => {
    const second = SET_TEST_PATH.replace('OrderTest', 'CartTest');
    const { read, fixed } = run({
      'build.gradle.kts': GRADLE_KTS.trimEnd(),
      [SET_TEST_PATH]: PLAIN_TEST,
      [second]: PLAIN_TEST.replace('OrderTest', 'CartTest'),
    });

    expect(read('build.gradle.kts')).toBe(GRADLE_KTS + KTS_TASK.replace(PLATFORM, ''));
    expect(fixed).toHaveLength(2);
  });

  it.each([
    [
      'declares test suites',
      `${GRADLE_KTS}testing {\n}\n`,
      PLAIN_TEST,
      'this build file declares test suites that the fix does not follow',
    ],
    [
      'runs TestNG tests',
      GRADLE_KTS,
      `import org.testng.annotations.Test;\n${PLAIN_TEST}`,
      'the tests run on TestNG, which the fix does not configure',
    ],
  ])('is not added to a build that %s', (_case, build, test, reason) => {
    const { notes, read } = run({ 'build.gradle.kts': build, [SET_TEST_PATH]: test });

    expect(notes).toEqual([reason]);
    expect(read('build.gradle.kts')).toBe(build);
  });

  it('is not planned for a test outside a source set or without a build file', () => {
    const { notes, fixed } = run({ 'OrderTest.java': PLAIN_TEST, [SET_TEST_PATH]: PLAIN_TEST });

    expect([notes, fixed]).toEqual([[], []]);
  });

  it('is not planned without a project to read', () => {
    expect(unrunTestsRecipe.plan({ files: [], inputs: {} })).toEqual({ fixes: [] });
  });
});

describe('the Surefire name of an integration test', () => {
  it.each([
    ['IT', ORDER_IT.replaceAll('OrderIT', 'IT'), 'IT has no name that Surefire collects'],
    [
      'OrderIT',
      ORDER_IT.replace('void places() {}', 'void places() {\n    log("OrderIT");\n  }'),
      'OrderIT appears in a string of the class',
    ],
  ])('is not given to %s', (name, text, reason) => {
    const path = `src/test/java/shop/${name}.java`;
    const { notes, read } = run({ 'pom.xml': POM, [path]: text });

    expect(notes).toEqual([reason]);
    expect(read(path)).toBe(text);
  });
});
