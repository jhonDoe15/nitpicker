import path from 'node:path';
import { mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { moduleOf } from '../../builds/gradle-answer/read-answer.mts';
import { answeredModuleFields } from '../../builds/gradle-answer/test-support/gradle-files.mts';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { fieldOf } from '../../../../shared/values/readers.mts';
import { listedFiles } from '../compile-sets/answered-sets.mts';
import { dependencyReport } from '../guards/maven-dependencies.mts';
import { answeredLint } from '../guards/answered-lint.mts';
import { lintPlan } from '../guards/maven-guards.mts';
import { moduleManifest } from '../manifest/maven-manifest.mts';
import { MAVEN_REPORT_DIRECTORY } from '../typed/maven-values.mts';
import { answeredModules } from './answered-modules.mts';
import { removeAnsweredReports } from './answered-preset.mts';

const projectWith = useTempProjects('nitpicker-answered-layouts-');
const SETS = [{ name: 'main' }];
const AWAITILITY = '/jars/awaitility-4.2.2.jar';

function analyzed(root: string, fields: Readonly<Record<string, unknown>>) {
  const [only] = answeredModules(
    { projectRoot: root, modules: [moduleOf(fields)], others: [] },
    {},
  );
  if (only === undefined) {
    throw new Error('no module');
  }
  return only;
}

describe('an answered module', () => {
  it('lints the files that each source set lists, also when two sets share a folder', () => {
    const sets = [
      { name: 'main', listed: ['/p/src/A.java'] },
      { name: 'test', listed: ['/p/src/ATest.java'] },
    ];
    const { module } = analyzed('/p', answeredModuleFields('/p', { name: 'p', sets }));
    const roots = ['/p/src'];

    expect(fieldOf(answeredLint(module), 'sources')).toEqual(['/p/src/A.java']);
    expect(listedFiles(module, { test: false, roots })).toEqual(['/p/src/A.java']);
    expect(listedFiles(module, { test: true, roots })).toEqual(['/p/src/ATest.java']);
    expect(listedFiles(module, { test: true, roots: ['/p/other'] })).toEqual([]);
    expect(listedFiles({}, { test: true, roots })).toBeUndefined();
  });

  it('takes its dependencies from the answer, not from a build file', () => {
    const { module } = analyzed('/p', answeredModuleFields('/p', { name: 'p', sets: SETS }));

    expect(dependencyReport({ module, resolved: [], reactor: [] })).toEqual({
      buildFile: 'build.gradle.kts',
      analyzed: false,
      classDirectories: ['/p/build/classes/java/main'],
      declared: [],
    });
  });

  it('names its files from the checked folder in the lint and dependency reports', () => {
    const fields = answeredModuleFields('/p/app', { name: 'app', sets: SETS });
    const { module, classpaths } = analyzed('/p', fields);
    const project = { projectRoot: '/p', baselineRoot: undefined, reactor: [] };

    expect(dependencyReport({ module, resolved: [], reactor: [] })['buildFile']).toBe(
      'app/build.gradle.kts',
    );
    const plan = lintPlan({ module, classpaths, project, tools: {}, spawn: undefined });
    expect([plan['basedir'], plan['reportRoot']]).toEqual(['/p/app', '/p']);
  });

  it('knows the build folders of all projects, those without Java included', () => {
    const app = moduleOf(answeredModuleFields('/p/app', { name: 'app', sets: SETS }));
    const platform = {
      path: ':bom',
      directory: '/p/bom',
      buildDirectory: '/p/bom/out',
      requires: [],
    };
    const [only] = answeredModules({ projectRoot: '/p', modules: [app], others: [platform] }, {});

    expect(only?.module.answered?.buildFolders).toEqual(['/p/app/build', '/p/bom/out']);
  });

  it('names no generated folder for a source set without processor output', () => {
    const sets = [{ name: 'main', processorOutput: null }];
    const { module } = analyzed('/p', answeredModuleFields('/p', { name: 'p', sets }));

    expect(fieldOf(answeredLint(module), 'generatedSources')).toEqual([]);
  });

  it.each([
    ['test', true],
    ['integrationTest', false],
  ])('offers Awaitility to its tests when it is on the class path of %s: %s', (name, offered) => {
    const sets = [{ name: 'main' }, { name, classpath: [AWAITILITY] }];
    const { module, classpaths } = analyzed('/p', answeredModuleFields('/p', { name: 'p', sets }));

    expect(moduleManifest({ module, classpaths, pinned: {} })['testAwaitility']).toBe(offered);
  });
});

describe('removeAnsweredReports', () => {
  it('removes the reports of the modules and of a root that is none, and keeps other files', () => {
    const root = projectWith({ 'lib/target/own.txt': 'kept' });
    const lib = path.join(root, 'lib');
    for (const directory of [root, lib]) {
      mkdirSync(path.join(directory, MAVEN_REPORT_DIRECTORY), { recursive: true });
      writeFileSync(path.join(directory, MAVEN_REPORT_DIRECTORY, 'x.json'), '');
    }

    removeAnsweredReports(root, [moduleOf(answeredModuleFields(lib, { name: 'lib', sets: [] }))]);

    expect(readdirSync(root, { recursive: true }).map(String).toSorted()).toEqual([
      'lib',
      path.join('lib', 'target'),
      path.join('lib', 'target', 'own.txt'),
    ]);
  });
});
