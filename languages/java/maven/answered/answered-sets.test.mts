import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { moduleOf } from '../../builds/gradle-answer/read-answer.mts';
import { answeredModuleFields } from '../../builds/gradle-answer/test-support/gradle-files.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { mainClassFolders, testClassFolders } from '../compile-sets/answered-sets.mts';
import { compileSets } from '../compile-sets/compile-sets.mts';
import { compilerOf } from '../compile-sets/compiler-types.mts';
import { compiledBy } from '../effects/maven-effects-engine.mts';
import { inputLines } from '../effects/maven-effects.mts';
import { spotbugsEnginePlan } from '../security/spotbugs-engine-plan.mts';
import type { MavenModule } from '../typed/maven-values.mts';
import { answeredDependencies } from '../guards/answered-dependencies.mts';
import { answeredLint } from '../guards/answered-lint.mts';
import { answeredModules } from './answered-modules.mts';

const projectWith = useTempProjects('nitpicker-answered-sets-');
const SETS = [
  { name: 'main', classpath: ['/jars/a.jar'] },
  { name: 'test' },
  { name: 'dockerTest' },
];

function moduleIn(root: string): MavenModule {
  const modules = [moduleOf(answeredModuleFields(root, { name: 'p', sets: SETS }))];
  const [only] = answeredModules({ projectRoot: root, modules, others: [] }, {});
  if (only === undefined) {
    throw new Error('no module');
  }
  return only.module;
}

describe('the source sets of an answered module', () => {
  it('are compiled with their own class and processor paths', () => {
    const module = moduleIn('/p');
    const classpaths = { mainCompile: [], mainRuntime: [], testCompile: [], testRuntime: [] };
    const sets = compileSets(
      { module, classpaths, files: { main: [], test: [] } },
      compilerOf(undefined),
      true,
    );

    expect(sets.map((set) => [set.name, set.test, set.sources, set.own])).toEqual([
      ['main', false, ['/p/src/main/java/demo/A.java'], ['/p/build/classes/java/main']],
      [
        'test',
        true,
        ['/p/src/test/java/demo/A.java'],
        ['/p/build/classes/java/main', '/p/build/classes/java/test'],
      ],
      [
        'dockerTest',
        true,
        ['/p/src/dockerTest/java/demo/A.java'],
        ['/p/build/classes/java/main', '/p/build/classes/java/dockerTest'],
      ],
    ]);
    expect(sets.map((set) => [set.classpath, set.processorPath])).toEqual([
      [['/jars/a.jar', '/p/build/classes/java/main'], ['/jars/main-processor.jar']],
      [[], ['/jars/test-processor.jar']],
      [[], ['/jars/dockerTest-processor.jar']],
    ]);
  });

  it('are linted one by one, each with its own folders', () => {
    const root = '/p';
    const { tests, ...main } = answeredLint(moduleIn(root));

    expect(main).toEqual({
      name: 'main',
      sources: [path.join(root, 'src/main/java/demo/A.java')],
      generatedSources: [path.join(root, 'build/generated/sources/annotationProcessor/java/main')],
      classDirectory: path.join(root, 'build/classes/java/main'),
      classpath: ['/jars/a.jar'],
      processorPath: ['/jars/main-processor.jar'],
      javac: '/jdks/21/bin/javac',
      compiler: {
        release: '17',
        source: undefined,
        target: undefined,
        encoding: 'UTF-8',
        args: ['-parameters'],
      },
    });
    expect([tests].flat().map((set) => [fieldOf(set, 'name'), fieldOf(set, 'sources')])).toEqual([
      ['test', [path.join(root, 'src/test/java/demo/A.java')]],
      ['dockerTest', [path.join(root, 'src/dockerTest/java/demo/A.java')]],
    ]);
  });

  it('change nothing in the lint of a Maven module', () => {
    expect(answeredLint({ ...moduleIn('/p'), answered: undefined })).toEqual({});
  });
});

describe('answeredDependencies', () => {
  it('writes what the Gradle task writes, relative to the module', () => {
    const root = projectWith({ 'classes/demo/A.class': '' });

    expect(
      answeredDependencies({
        basedir: root,
        pomFile: path.join(root, 'build.gradle'),
        outputDirectory: path.join(root, 'classes'),
        declared: [{ configuration: 'api', group: 'g', name: 'n', archives: ['/jars/n.jar'] }],
      }),
    ).toEqual({
      buildFile: 'build.gradle.kts',
      analyzed: true,
      classDirectories: [path.join(root, 'classes')],
      declared: [
        {
          configuration: 'api',
          group: 'g',
          name: 'n',
          archives: ['n.jar'],
          archivePaths: ['/jars/n.jar'],
        },
      ],
    });
  });
});

describe('the class folders of an answered module with a second language', () => {
  function mixed(files: readonly string[]): { root: string; module: MavenModule } {
    const root = projectWith({});
    for (const file of files) {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), '');
    }
    const module = moduleIn(root);
    const answered = module.answered;
    if (answered === undefined) {
      throw new Error('no answer');
    }
    const sets = answered.sets.map((set) => ({
      ...set,
      classFolders: [set.classDirectory, path.join(root, 'kotlin', set.name)],
    }));
    return { root, module: { ...module, answered: { ...answered, sets } } };
  }

  it('are javac and every other folder that holds classes', () => {
    const { root, module } = mixed(['kotlin/main/A.class', 'kotlin/dockerTest/B.class']);
    const java = (name: string): string => path.join(root, 'build/classes/java', name);

    expect(mainClassFolders(module)).toEqual([java('main'), path.join(root, 'kotlin/main')]);
    expect(testClassFolders(module)).toEqual([
      java('test'),
      java('dockerTest'),
      path.join(root, 'kotlin/dockerTest'),
    ]);
  });

  it('are the own classes of Error Prone, for main and for tests', () => {
    const { root, module } = mixed(['kotlin/main/A.class', 'kotlin/test/B.class']);
    const classpaths = { mainCompile: [], mainRuntime: [], testCompile: [], testRuntime: [] };
    const sets = compileSets(
      { module, classpaths, files: { main: [], test: [] } },
      compilerOf(undefined),
      true,
    );
    const java = (name: string): string => path.join(root, 'build/classes/java', name);

    expect(sets[1]?.own).toEqual([
      java('main'),
      path.join(root, 'kotlin/main'),
      java('test'),
      path.join(root, 'kotlin/test'),
    ]);
  });

  it('tie a class path entry to the module, and are the main input of its effects', () => {
    const { root, module } = mixed(['kotlin/main/A.class']);
    const kotlin = path.join(root, 'kotlin/main');
    mkdirSync(path.join(root, 'build/classes/java/main'), { recursive: true });
    const classpaths = {
      mainCompile: [kotlin],
      mainRuntime: [],
      testCompile: [],
      testRuntime: [],
    };
    const lines = inputLines({ module, classpaths, options: [], projectRoot: root });

    expect(compiledBy(kotlin, module)).toBe(true);
    expect(lines.filter((line) => line.startsWith('main '))).toEqual([
      `main ${path.join(root, 'build/classes/java/main')}`,
      `main ${kotlin}`,
    ]);
    expect(lines.filter((line) => line.startsWith('dependency '))).toEqual([]);
  });

  it('are what the dependency report reads', () => {
    const { root, module } = mixed(['kotlin/main/A.class']);

    expect(answeredDependencies({ ...module, declared: [] })).toEqual({
      buildFile: 'build.gradle.kts',
      declared: [],
      analyzed: true,
      classDirectories: [
        path.join(root, 'build/classes/java/main'),
        path.join(root, 'kotlin/main'),
      ],
    });
  });

  it('leave SpotBugs to read a module that javac wrote no class of', () => {
    const { root, module } = mixed(['kotlin/main/A.class']);

    const plan = spotbugsEnginePlan({
      module,
      reportDir: path.join(root, 'target/nitpicker'),
      compiler: compilerOf({}),
      compileClasspath: [],
      auxiliary: [],
      javaHome: '/jdk',
      analyzeGenerated: false,
    });

    expect(plan).toBeUndefined();
  });
});
