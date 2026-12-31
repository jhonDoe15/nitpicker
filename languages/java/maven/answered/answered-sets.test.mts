import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { moduleOf } from '../../builds/gradle-answer/read-answer.mts';
import { answeredModuleFields } from '../../builds/gradle-answer/test-support/gradle-files.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { compileSets } from '../compile-sets/compile-sets.mts';
import { compilerOf } from '../compile-sets/compiler-types.mts';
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
  const [only] = answeredModules({ projectRoot: root, modules }, {});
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
    const root = projectWith({
      'src/main/java/demo/A.java': 'class A {}',
      'src/dockerTest/java/demo/D.java': 'class D {}',
    });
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
      ['test', []],
      ['dockerTest', [path.join(root, 'src/dockerTest/java/demo/D.java')]],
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
      buildFile: 'build.gradle',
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
