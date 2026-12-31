import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { coveredAnswer, leftToGradle, usesOwnRunner, wantedTools } from './own-runner.mts';
import { type GradleAnswer, moduleOf } from './read-answer.mts';
import { answeredModuleFields } from './test-support/gradle-files.mts';

const projectWith = useTempProjects('nitpicker-own-runner-');
const OWN = { NITPICKER_JAVA_RUNNER: 'own' };

function answerOf(root: string, other: readonly string[] = []): GradleAnswer {
  const module = moduleOf(answeredModuleFields(root, { name: 'p', sets: [{ name: 'main' }] }));
  return {
    others: [],
    unread: [],
    tools: {},
    modules: [
      {
        ...module,
        sets: module.sets.map((set) => ({
          ...set,
          classFolders: [...set.classFolders, ...other],
        })),
      },
    ],
  };
}

describe('usesOwnRunner', () => {
  it('is on only when asked for, for the Java preset, in quick and full runs', () => {
    const quick = { quick: true } as const;
    expect(
      [
        { policy: quick, environment: OWN },
        { policy: { ...quick, preset: 'java' }, environment: OWN },
        { policy: { ...quick, preset: 'kotlin' }, environment: OWN },
        { policy: {}, environment: OWN },
        { environment: OWN },
        { policy: quick, environment: {} },
      ].map((options) => usesOwnRunner(options)),
    ).toEqual([true, true, false, true, true, false]);
  });
});

describe('wantedTools', () => {
  it('names the tools of a quick run with the formatter of the project', () => {
    expect(Object.keys(wantedTools({ javaStyle: 'google', quick: true })).toSorted()).toEqual([
      'asm',
      'checkstyle',
      'errorprone',
      'forbiddenapis',
      'format',
      'pmd',
      'spotbugs',
      'spotbugsPlugins',
    ]);
  });
});

describe('coveredAnswer', () => {
  it('takes the answer of a project whose classes all come from Java', () => {
    const root = projectWith({ 'kotlin/readme.txt': '' });
    const answer = answerOf(root, [`${root}/kotlin`]);

    expect(coveredAnswer(root, {}, () => answer)).toEqual({ answer });
  });

  it('takes a quick run of a project with classes of another language, not yet a full one', () => {
    const root = projectWith({ 'kotlin/demo/A.class': '' });
    const answer = answerOf(root, [`${root}/kotlin`]);

    expect(coveredAnswer(root, { policy: { quick: true } }, () => answer)).toEqual({ answer });
    expect(coveredAnswer(root, {}, () => answer)).toEqual({
      left: ':p holds classes of a language other than Java, which a full run does not cover yet',
    });
  });

  it('leaves two projects in one folder to the Gradle tasks', () => {
    const { modules, ...answer } = answerOf('/p/app');
    const twice = modules.flatMap((module) => [module, { ...module, path: ':second' }]);

    expect(coveredAnswer('/p', {}, () => ({ ...answer, modules: twice }))).toEqual({
      left: ':second shares its folder with another project',
    });
  });

  it('leaves a project that does not compile to the Gradle tasks, which report why', () => {
    const covered = coveredAnswer('/p', {}, () => {
      throw new Error('Compilation failed');
    });

    expect(covered).toEqual({ left: 'Compilation failed' });
    expect(leftToGradle('Compilation failed')).toEqual({
      tool: 'java',
      message:
        'The Gradle tasks checked this project, although NITPICKER_JAVA_RUNNER=own is set: ' +
        'Compilation failed',
    });
  });

  it('does not ask a build again that ran out of time', () => {
    const late = Object.assign(new Error('too late'), {
      timedOut: { build: 'Gradle', minutes: 1 },
    });

    expect(() =>
      coveredAnswer('/p', {}, () => {
        throw late;
      }),
    ).toThrow(late);
  });

  it('asks a full run that ran out of time again without its tests, and reports the timeout', () => {
    const tests: (string | undefined)[] = [];
    const late = Object.assign(new Error('too late'), {
      timedOut: { build: 'Gradle', minutes: 1 },
    });
    const answer = answerOf('/p/app');

    const covered = coveredAnswer('/p', {}, (_root, question) => {
      tests.push(question.tests);
      if (question.tests !== 'skipped') {
        throw late;
      }
      return answer;
    });

    expect(tests).toEqual([undefined, 'skipped']);
    expect(covered).toEqual({
      answer,
      timedOut: [{ module: '.', tests: [], timedOut: { build: 'Gradle', minutes: 1 } }],
    });
  });
});
