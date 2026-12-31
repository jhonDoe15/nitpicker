import { describe, expect, it } from 'vitest';
import { moduleOf } from '../../builds/gradle-answer/read-answer.mts';
import {
  JDK,
  answeredModuleFields,
} from '../../builds/gradle-answer/test-support/gradle-files.mts';
import { answeredModules } from './answered-modules.mts';

const LIB = '/p/lib';
const LIB_CLASSES = `${LIB}/build/classes/java/main`;
const APP = '/p/app';
const APP_CLASSES = `${APP}/build/classes/java/main`;

function modulesOf(
  ...fields: readonly Record<string, unknown>[]
): ReturnType<typeof answeredModules> {
  return answeredModules(
    { projectRoot: '/p', modules: fields.map(moduleOf), others: [] },
    { PATH: '/bin', JAVA_HOME: '/jdks/other' },
  );
}

describe('answeredModules', () => {
  it('describes a module with two test source sets, the one named test first', () => {
    const [app] = modulesOf(
      answeredModuleFields(APP, {
        name: 'app',
        requires: [':lib'],
        sets: [
          { name: 'main', classpath: ['/jars/a.jar'] },
          { name: 'integrationTest', classpath: [APP_CLASSES, '/jars/b.jar'] },
          { name: 'test', classpath: [APP_CLASSES, '/jars/a.jar'] },
        ],
        developmentClasspath: ['/jars/dev.jar'],
      }),
    );

    const module = app?.module;
    expect([module?.basedir, module?.pomFile, module?.coordinates, module?.requires]).toEqual([
      APP,
      `${APP}/build.gradle.kts`,
      ':app',
      [':lib'],
    ]);
    expect([module?.outputDirectory, module?.testOutputDirectory]).toEqual([
      APP_CLASSES,
      `${APP}/build/classes/java/test`,
    ]);
    expect(module?.testSourceRoots).toEqual([
      `${APP}/src/integrationTest/java`,
      `${APP}/src/test/java`,
    ]);
    expect(app?.classpaths).toEqual({
      mainCompile: ['/jars/a.jar'],
      mainRuntime: [APP_CLASSES, '/jars/a.jar'],
      testCompile: ['/jars/b.jar', '/jars/a.jar'],
      testRuntime: [
        `${APP}/build/classes/java/integrationTest`,
        APP_CLASSES,
        '/jars/b.jar',
        `${APP}/build/classes/java/test`,
        '/jars/a.jar',
        '/jars/dev.jar',
      ],
      runtimeModules: [],
      dependencies: [],
    });
  });

  it('runs the tools of a module on the JDK that compiles it', () => {
    const [app] = modulesOf(answeredModuleFields(APP, { name: 'app', sets: [{ name: 'main' }] }));

    expect(app?.environment).toEqual({ PATH: '/bin', JAVA_HOME: JDK });
    expect(app?.module.testOutputDirectory).toBe(`${APP}/build/no-test-classes`);
  });

  it.each([
    ['class folder', LIB_CLASSES],
    ['jar', `${LIB}/build/libs/lib.jar`],
  ])('finds the module behind a %s on the runtime class path', (_kind, entry) => {
    const [app] = modulesOf(
      answeredModuleFields(APP, { name: 'app', sets: [{ name: 'main', classpath: [entry] }] }),
      answeredModuleFields(LIB, { name: 'lib', sets: [{ name: 'main' }] }),
    );

    expect(app?.classpaths.runtimeModules).toEqual(['lib']);
  });

  it('says which module has no main source set', () => {
    expect(() => modulesOf(answeredModuleFields(APP, { name: 'app', sets: [] }))).toThrow(
      "Gradle's answer names no main source set for :app",
    );
  });
});

it.each([
  ['quick', []],
  ['full', ['jmh']],
] as const)('says what PIT runs and which test sets a %s run finds no task for', (run, unrun) => {
  const mutation = { tests: [], classpath: [], jvmArgs: [], options: [], launcher: [] };
  const fields = answeredModuleFields(APP, {
    name: 'app',
    sets: [{ name: 'main' }, { name: 'test', ran: true }, { name: 'jmh' }],
    tests: {
      tasks: [
        { name: 'test', results: '/r', execution: '/e.exec', mutation },
        { name: 'other', results: '/o' },
      ],
      archunit: [],
    },
  });

  const [app] = answeredModules(
    { projectRoot: '/p', modules: [moduleOf(fields)], others: [], run },
    {},
  );

  expect([
    app?.module.answered?.mutationRuns?.map(({ name }) => name),
    app?.module.answered?.unrunTestSets?.map(({ name }) => name),
    app?.module.jacocoDestFiles,
  ]).toEqual([['test'], unrun, ['/e.exec']]);
});
