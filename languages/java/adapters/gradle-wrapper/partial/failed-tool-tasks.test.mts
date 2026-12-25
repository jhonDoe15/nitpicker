import { describe, expect, it } from 'vitest';
import {
  failedProjects,
  failedTasksByProject,
  failedToolTasks,
  failedToolRecord,
  keptModuleFindings,
  skippedModuleFindings,
} from './failed-tool-tasks.mts';
import type { FailedToolTasks } from './failed-tool-tasks.mts';

const PMD_TASK = 'nitpickerPmd';

const TOO_LONG =
  "> Process 'command '/jdk/bin/java'' could not be started because the command line exceed operating system limits.";

function failure(index: number, first: string, detail: string): string {
  return [
    `${String(index)}: Task failed with an exception.`,
    '-----------',
    '* Where:',
    "Script '/n/lint-tasks.gradle' line: 32",
    '',
    '* What went wrong:',
    first,
    detail,
    '',
    '* Try:',
    '> Run with --stacktrace option to get the stack trace.',
    '==============================================================================',
  ].join('\n');
}

const FORBIDDEN = failure(
  1,
  "Execution failed for task ':docs:processor:nitpickerForbiddenApis' (registered in script '/n/lint-tasks.gradle').",
  TOO_LONG,
);
const ROOT_PMD = failure(
  2,
  "Execution failed for task ':nitpickerPmd'.",
  '> PMD failed\n   with exit code 5',
);
const COMPILE = failure(
  2,
  "Execution failed for task ':core:compileJava'.",
  '> Compilation failed; see the compiler output below.',
);

function validationFailure(index: number, project: string, problem: string): string {
  return [
    `${String(index)}: Task failed with an exception.`,
    '-----------',
    '* What went wrong:',
    `${problem} found with the configuration of task '${project}:nitpickerCpd' (type 'DefaultTask').`,
    "  - Gradle detected a problem with the following location: '/k/clients/build/generated/main/java'.",
    '    ',
    `    Reason: Task '${project}:nitpickerCpd' uses this output of task '${project}:processMessages' without ` +
      'declaring an explicit or implicit dependency.',
    '    ',
    '    Possible solutions:',
    `      1. Declare task '${project}:processMessages' as an input of '${project}:nitpickerCpd'.`,
    '',
    '* Try:',
    "> Declare task ':clients:processMessages' as an input of ':clients:nitpickerCpd'",
    '==============================================================================',
  ].join('\n');
}

describe('failed nitpicker tool tasks in a Gradle failure', () => {
  it('lists a tool task that Gradle refused to run over its configuration, with the reason Gradle gave', () => {
    const output =
      'FAILURE: Build completed with 2 failures.\n\n' +
      `${validationFailure(1, ':clients', 'Some problems were')}\n\n` +
      `${validationFailure(2, ':raft', 'A problem was')}\n`;

    expect(failedToolTasks(output)).toEqual(
      [':clients', ':raft'].map((project) => ({
        project,
        task: 'nitpickerCpd',
        reason:
          `Task '${project}:nitpickerCpd' uses this output of task '${project}:processMessages' without ` +
          'declaring an explicit or implicit dependency.',
      })),
    );
  });

  it('treats a configuration problem of a build task as a failed build', () => {
    const output = validationFailure(1, ':clients', 'A problem was').replace(
      "task ':clients:nitpickerCpd' (type",
      "task ':clients:compileJava' (type",
    );

    expect(failedToolTasks(output)).toBe(undefined);
  });

  it('lists each failed tool task with its project and reason', () => {
    const output = `FAILURE: Build completed with 2 failures.\n\n${FORBIDDEN}\n\n${ROOT_PMD}\n`;

    expect(failedToolTasks(output)).toEqual([
      {
        project: ':docs:processor',
        task: 'nitpickerForbiddenApis',
        reason:
          "Process 'command '/jdk/bin/java'' could not be started because the command line exceed operating system limits.",
      },
      { project: ':', task: PMD_TASK, reason: 'PMD failed with exit code 5' },
    ]);
  });

  it('gives the failure of work a task ran on a Gradle worker without the worker line', () => {
    const output = failure(
      1,
      "Execution failed for task ':nitpickerSpotbugs'.",
      '> A failure occurred while executing NitpickerToolWork\n   > GeneratedClasses exited with 1: no classes',
    );

    expect(failedToolTasks(output)).toEqual([
      {
        project: ':',
        task: 'nitpickerSpotbugs',
        reason: 'GeneratedClasses exited with 1: no classes',
      },
    ]);
  });

  it('does not treat a build as partly checked when anything else failed too', () => {
    expect(
      failedToolTasks(`FAILURE: Build completed with 2 failures.\n\n${FORBIDDEN}\n\n${COMPILE}\n`),
    ).toBe(undefined);
    expect(failedToolTasks('FAILURE: Build failed with an exception.\nno details')).toBe(undefined);
    expect(
      failedToolTasks(
        "* What went wrong:\nA problem occurred configuring project ':core'.\n> Boom",
      ),
    ).toBe(undefined);
  });

  it('notes the tasks once across reruns and keeps the first error', () => {
    const record = failedToolRecord();
    const first = new Error('first');

    expect(record.noteTasks({ output: FORBIDDEN, error: first })).toBe(true);
    expect(record.noteTasks({ output: FORBIDDEN, error: new Error('second') })).toBe(true);
    expect(record.noteTasks({ output: COMPILE, error: new Error('third') })).toBe(false);

    const noted = record.current();
    expect([noted.tasks.length, noted.error, [...failedProjects(noted)]]).toEqual([
      1,
      first,
      [':docs:processor'],
    ]);
  });

  it('reports each skipped project as a tool error, with the failed task or the project it waited for', () => {
    const noted: FailedToolTasks = { tasks: failedToolTasks(FORBIDDEN) ?? [], error: undefined };

    expect(
      skippedModuleFindings(
        [
          { path: ':docs:processor', dir: 'docs/processor' },
          { path: ':app', dir: 'app' },
        ],
        noted,
      ),
    ).toEqual([
      {
        tool: 'gradle',
        rule: 'module-build-failed',
        path: 'docs/processor',
        identity: 'module-build-failed::docs:processor',
        message:
          'A nitpicker tool task failed in Gradle project :docs:processor, so its checks did not run; the other ' +
          "projects were checked. Gradle: nitpickerForbiddenApis failed: Process 'command '/jdk/bin/java'' could " +
          'not be started because the command line exceed operating system limits.',
        classification: 'tool-error',
      },
      {
        tool: 'gradle',
        rule: 'module-build-failed',
        path: 'app',
        identity: 'module-build-failed::app',
        message:
          'A nitpicker tool task failed in Gradle project :app, so its checks did not run; the other projects ' +
          'were checked. Gradle: it was not checked because a project it depends on failed (:docs:processor)',
        classification: 'tool-error',
      },
    ]);
  });

  it('reports a build stopped at its deadline once, naming the projects it did not reach', () => {
    const record = failedToolRecord();
    const stopped = Object.defineProperty(new Error('stopped'), 'timedOut', {
      value: { build: 'Gradle', minutes: 20 },
    });
    const skipped = Array.from({ length: 12 }, (_, index) => ({
      path: `:m${String(index)}`,
      dir: `m${String(index)}`,
    }));

    expect([record.noteStopped(new Error('other')), record.current().stoppedAfterMinutes]).toEqual([
      false,
      undefined,
    ]);
    expect([record.noteStopped(stopped), record.current().error]).toEqual([true, stopped]);
    const noted = record.current();
    expect(skippedModuleFindings(skipped, noted)).toEqual([
      {
        tool: 'gradle',
        rule: 'module-build-failed',
        path: '.',
        identity: 'module-build-failed:deadline',
        message:
          'Gradle was stopped at its 20-minute deadline before the checks of 12 Gradle projects finished ' +
          '(:m0, :m1, :m2, :m3, :m4, :m5, :m6, :m7, :m8, :m9 and 2 more); the projects that finished were ' +
          'checked. Set NITPICKER_GRADLE_TIMEOUT_MINUTES to give each Gradle command more time',
        classification: 'tool-error',
      },
    ]);
    expect(skippedModuleFindings([], noted)).toEqual([]);
  });
});

describe('a failed PMD or Jacoco task', () => {
  it('is listed by project with the other kept tasks of its project, apart from skipping tasks', () => {
    const output = [
      FORBIDDEN,
      ROOT_PMD,
      failure(3, "Execution failed for task ':nitpickerJacoco'.", '> Jacoco failed'),
      validationFailure(4, ':clients', 'A problem was'),
    ].join('\n\n');
    const noted: FailedToolTasks = { tasks: failedToolTasks(output) ?? [], error: undefined };

    expect([...failedTasksByProject(noted)]).toEqual([
      [':', [PMD_TASK, 'nitpickerJacoco']],
      [':clients', ['nitpickerCpd']],
    ]);
  });

  it('keeps its project and is reported as a tool error naming the task', () => {
    const noted: FailedToolTasks = { tasks: failedToolTasks(ROOT_PMD) ?? [], error: undefined };
    expect([...failedProjects(noted)]).toEqual([]);
    expect(
      keptModuleFindings([{ path: ':', dir: '' }], noted).map(({ identity }) => identity),
    ).toEqual(['module-build-failed:::nitpickerPmd']);
  });
});

describe('a failed CPD task', () => {
  const noted: FailedToolTasks = {
    tasks: failedToolTasks(validationFailure(1, ':clients', 'A problem was')) ?? [],
    error: undefined,
  };

  it('keeps its project, so the other tools of that project are still read', () => {
    expect([...failedProjects(noted)]).toEqual([]);
    expect([...failedProjects({ ...noted, tasks: failedToolTasks(FORBIDDEN) ?? [] })]).toEqual([
      ':docs:processor',
    ]);
  });

  it('is reported as a tool error naming the task, on the project it ran in', () => {
    expect(keptModuleFindings([{ path: ':clients', dir: 'clients' }], noted)).toEqual([
      {
        tool: 'gradle',
        rule: 'module-build-failed',
        path: 'clients',
        identity: 'module-build-failed::clients:nitpickerCpd',
        message:
          'The nitpicker task nitpickerCpd failed in Gradle project :clients, so some or all of its findings are missing; ' +
          "the project's other checks ran. Gradle: Task ':clients:nitpickerCpd' uses this output of task " +
          "':clients:processMessages' without declaring an explicit or implicit dependency.",
        classification: 'tool-error',
      },
    ]);
    expect(keptModuleFindings([{ path: ':other', dir: 'other' }], noted)).toEqual([]);
  });
});

describe('the reason and the projects a failed tool task names', () => {
  const FIRST = "Execution failed for task ':nitpickerPmd'.";

  it('is the first line when Gradle gave no detail', () => {
    expect(failedToolTasks(`* What went wrong:\n${FIRST}\n`)).toEqual([
      { project: ':', task: PMD_TASK, reason: FIRST },
    ]);
  });

  it('is cut after 600 characters', () => {
    const [found] = failedToolTasks(`* What went wrong:\n${FIRST}\n> ${'x'.repeat(601)}\n`) ?? [];

    expect(found?.reason).toBe(`${'x'.repeat(600)}...`);
  });

  it('names a skipped root project by its folder', () => {
    const tasks = [{ project: ':', task: PMD_TASK, reason: 'r' }];

    expect(
      skippedModuleFindings([{ path: ':', dir: '' }], { tasks, error: undefined }).map(
        ({ path }) => path,
      ),
    ).toEqual(['.']);
  });

  it('counts no further projects when a stopped build named them all', () => {
    const [finding] = skippedModuleFindings([{ path: ':lib', dir: 'lib' }], {
      tasks: [],
      error: undefined,
      stoppedAfterMinutes: 3,
    });

    expect(finding?.message).toBe(
      'Gradle was stopped at its 3-minute deadline before the checks of 1 Gradle projects finished ' +
        '(:lib); the projects that finished were checked. ' +
        'Set NITPICKER_GRADLE_TIMEOUT_MINUTES to give each Gradle command more time',
    );
  });
});
